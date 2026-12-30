//! The falling things and what has settled, with the physics kept simple
//! but true to life:
//!
//! - Wind is the air moving, in gusts. Things fall through it at their own
//!   speed and catch up with it at their own rate: a snowflake is so light
//!   (about 1 m/s falling) it takes the air's speed almost at once; a
//!   raindrop is heavy and fast (4-9 m/s) and bends with the wind slowly;
//!   petals and leaves are in between, and sand rides the wind.
//! - Snow settles on edges and builds up (a height per 2 px column: a
//!   "pile"), slides down a slope steeper than snow holds, rounds off at the
//!   ends and slips over them when full; it rides along when its window
//!   moves and is shaken off by a fast drag. Rain melts it. Sand piles the
//!   same way, at its own (steeper) slope, under any snow.
//! - A raindrop landing throws up a small crown of droplets and leaves a
//!   ripple; its water lies on the edge as a film, spreads, slowly dries,
//!   and runs off the ends: it gathers at a corner, runs down the window's
//!   side, and drops off the bottom corner.
//! - A petal or a leaf flutters down: it rocks to and fro, gliding sideways
//!   as it tips and dropping faster when it's edge-on; some leaves tumble.
//!   They come to rest on edges one by one, lie there a while, and a strong
//!   gust lifts them off again.
//! - Sand falls straight in still air; wind carries it. It hops along edges when the wind is strong
//!   (saltation), and drifts up where it settles.
//! - Near a window's side the air piles up and flows away along it, so few
//!   things touch it; nothing goes into a window, and nothing bounces off
//!   one (a snow crystal or a petal is soft).
//! - Together: rain wets sand (darker, and it stays put in the wind),
//!   soaks snow to slush and melts it, and holds petals and leaves down or
//!   floats them along; sand on snow lies in it and is left when it melts;
//!   snow and sand cover the petals and leaves that lie there.
//! - The pointer stirs the air: things move out of its way, rain breaks on
//!   it, a click sends a gust, and moving along an edge pushes what lies there
//!   along with it.
//!
//! Particles live in parallel arrays (one pass each, nothing allocated a
//! frame); free slots are kept on a list.

use crate::gpu::{Cell, Sprite, TILE};
use crate::ledges::Scene;
use std::collections::HashMap;
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

/// Pile column width in pixels.
const COL: i32 = 2;
/// How often a flake that touches a window's side sticks for a moment
/// (dry snow mostly doesn't; wet snow would).
const STICK: f32 = 0.25;
/// Drag speed (px/s) that shakes a window's snow off.
const SHAKE: f32 = 2200.0;
/// Gravity for thrown things (droplets, drips, scooped snow), px/s² at
/// 96 dpi.
const GRAVITY: f32 = 2400.0;
/// So this many pixels are a metre (what's light falls slower than that:
/// it's seen from further away).
const METRE: f32 = GRAVITY / 9.81;

/// How fast a snowflake `d` px across falls through still air (px/s at 96
/// dpi). Flakes are loose and light: a big one hardly falls faster than a
/// small one, as its size to the power 0.16 (Locatelli and Hobbs, 1974).
fn snow_falls(d: f32) -> f32 {
    66.0 * (d / 5.0).powf(0.16)
}
/// A flake's mass goes as its size squared (theirs too): this size brings
/// one flake's worth of snow to a pile.
const FLAKE: f32 = 6.3;

/// How fast a sand grain drawn `d` px across falls (px/s at 96 dpi). They
/// stand for grains of 0.15 to 0.45 mm, 1 to 3 m/s in air (Ferguson and
/// Church, 2004): there the size matters nearly in full.
fn sand_falls(d: f32) -> f32 {
    let m = (0.15 + (d - 1.4).max(0.0) * 0.3) * 1e-3;
    let rg = (2650.0 - 1.2) / 1.2 * 9.81;
    rg * m * m / (18.0 * 1.5e-5 + (0.75 * rg * m * m * m).sqrt()) * METRE
}

/// When things fall in front of windows too: the nearest of them (by `z`)
/// do, the rest still land on the edges.
const IN_FRONT: f32 = 0.45;

const WATER: [f32; 3] = [0.80, 0.88, 0.97];
const SAND: [f32; 3] = [0.86, 0.74, 0.52];
const WET_SAND: [f32; 3] = [0.55, 0.43, 0.27];
const SLUSH: [f32; 3] = [0.70, 0.77, 0.85];
const PETAL: [f32; 3] = [1.0, 0.80, 0.87];
const LEAVES: [[f32; 3]; 5] = [
    [0.88, 0.47, 0.13],
    [0.78, 0.26, 0.11],
    [0.93, 0.71, 0.22],
    [0.58, 0.35, 0.16],
    [0.70, 0.55, 0.18],
];

/// What a particle is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Snow,
    Rain,
    Petal,
    Leaf,
    Sand,
    /// A droplet thrown up by a splash.
    Spray,
    /// A drop falling from an edge.
    Drip,
    /// Water running down a window's side (uses the "hug" fields).
    Runner,
    /// The ripple a drop leaves (stays put while it fades).
    Ring,
}

/// A tiny, fast random generator (xorshift); quality doesn't matter here.
pub struct Rng(pub u32);
impl Rng {
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

pub struct Pile {
    /// Screen x of column 0 (even), and the top edge it sits on.
    x0: i32,
    y: i32,
    /// Per column: how much of the snow is sand that fell on it, and the
    /// water the snow and sand there have soaked up (`soaked`: in all).
    grit: Vec<f32>,
    damp: Vec<f32>,
    soaked: f32,
    /// The exact left and right sides (the columns are even pixels).
    span: (f32, f32),
    /// Per column: snow depth, sand depth under it, water on top (px).
    h: Vec<f32>,
    sd: Vec<f32>,
    w: Vec<f32>,
    /// All its water (0: nothing to flow).
    wet: f32,
    /// Water gathering at each end, about to run off (left, right).
    gather: [f32; 2],
    /// How wet the window's sides are (left, right) from water run down
    /// them; it dries off slowly.
    sides: [f32; 2],
    /// How much gathers at each end before it goes as a drop (each its own).
    drop: [f32; 2],
    /// Its ends are edges things slide off.
    ends: bool,
    /// How rounded its window's corners are (pixels).
    round: f32,
    /// Gives each pile its own gentle waves, and where along it a thin film
    /// of water draws together (per column).
    seed: f32,
    bead: Vec<f32>,
    /// There may be sand in its snow.
    gritty: bool,
    /// `cap` of every column, for snow and for sand (looked up by all that
    /// lands), and what it was worked out for.
    caps: [Vec<f32>; 2],
    caps_for: (i32, f32, f32),
    /// Where its window was, and when (for riding along / shaking off).
    at: (i32, i32),
    when: Instant,
    /// When its window last moved (none yet: never).
    moved: Option<Instant>,
    /// Snow landing on a full edge pushes what's there outward: how much
    /// has built up toward each end, and how much it takes to slide.
    push: [f32; 2],
    limit: [f32; 2],
    /// A slide at each end: seconds left, and how much of the edge (px).
    slide: [(f32, f32); 2],
    /// Snow and sand going over each end, not yet falling.
    spill: [f32; 2],
    /// How fast what goes over each end is being pushed (px/s; it eases
    /// off when the push does), and the water in what's being moved.
    fling: [f32; 2],
    wet_load: f32,
    spill_sand: [f32; 2],
    /// Seconds more that it may be sliding down its own slopes.
    active: f32,
    /// The pointer in it: how far along, and how many columns behind it the
    /// heap it pushes reaches (and which way it pushed).
    rel: Option<f32>,
    back: (i32, i32),
}

impl Pile {
    fn new(x0: i32, y: i32, width: i32, ends: bool, seed: f32) -> Pile {
        let span = (x0 as f32, (x0 + width) as f32);
        let x0 = x0 & !1;
        let n = (width / COL + 1).max(1) as usize;
        Pile {
            x0,
            y,
            span,
            h: vec![0.0; n],
            sd: vec![0.0; n],
            w: vec![0.0; n],
            grit: vec![0.0; n],
            damp: vec![0.0; n],
            soaked: 0.0,
            wet: 0.0,
            gather: [0.0; 2],
            sides: [0.0; 2],
            drop: [2.2; 2],
            ends,
            round: 8.0,
            seed,
            bead: Pile::beads(n, seed),
            gritty: false,
            caps: Default::default(),
            caps_for: Default::default(),
            at: (x0, y),
            when: Instant::now(),
            moved: None,
            push: [0.0; 2],
            limit: [60.0; 2],
            slide: [(0.0, 0.0); 2],
            spill: [0.0; 2],
            fling: [0.0; 2],
            wet_load: 0.0,
            spill_sand: [0.0; 2],
            active: 0.0,
            rel: None,
            back: (0, 0),
        }
    }

    fn beads(n: usize, seed: f32) -> Vec<f32> {
        (0..n).map(|c| (c as f32 * 0.41 + seed).sin() * (c as f32 * 0.13 + seed * 1.9).sin()).collect()
    }

    /// How deep snow and sand lie on column c.
    fn depth(&self, c: usize) -> f32 {
        self.h[c] + self.sd[c]
    }

    /// Too steep to hold anything there (a corner's curve): it goes over.
    fn too_steep(&self, c: usize) -> bool {
        (c.min(self.h.len() - 1 - c) as i32 * COL) as f32 + 1.0 < self.round * 0.3
    }

    /// The sand in that much of column c's snow.
    fn grit_in(&self, c: usize, snow: f32) -> f32 {
        if self.h[c] > 0.001 { self.grit[c].min(self.h[c]) * snow / self.h[c] } else { 0.0 }
    }

    /// How much water column c can soak up, and how soaked it is (0..1).
    fn soaks(&self, c: usize) -> f32 {
        0.35 * self.sd[c] + 0.25 * self.h[c]
    }
    fn soggy(&self, c: usize) -> f32 {
        if self.damp[c] < 0.02 { 0.0 } else { (self.damp[c] / self.soaks(c).max(0.05)).min(1.0) }
    }

    /// Move up to `amount` from column a to b (snow first: it's on top).
    fn shift(&mut self, a: usize, b: usize, amount: f32) {
        let snow = amount.min(self.h[a]);
        let sand = (amount - snow).min(self.sd[a]);
        let grit = self.grit_in(a, snow);
        self.grit[a] -= grit;
        self.grit[b] += grit;
        self.h[a] -= snow;
        self.h[b] += snow;
        let water = self.damp[a] * (snow + sand) / (self.depth(a) + snow).max(0.01);
        self.sd[a] -= sand;
        self.sd[b] += sand;
        self.damp[a] -= water;
        self.damp[b] += water;
    }

    /// Slopes steeper than snow holds slide down, and what reaches an end
    /// goes over it.
    fn relax(&mut self, slope: f32) {
        let pairs = self.h.len().saturating_sub(1);
        // (Only by where something moved last time: the rest still holds.)
        let (mut lo, mut hi) = (0, pairs);
        for pass in 0..8 {
            let ahead = pass % 2 == 0;
            let (mut from, mut to) = (pairs, 0);
            let mut at = if ahead { lo } else { hi };
            while if ahead { at < hi.max(to) } else { at > lo.min(from) } {
                let a = if ahead { at } else { at - 1 };
                at = if ahead { at + 1 } else { at - 1 };
                let d = (self.depth(a) - self.curve(a).0) - (self.depth(a + 1) - self.curve(a + 1).0);
                if d > slope {
                    self.shift(a, a + 1, (d - slope) * 0.5);
                } else if d < -slope {
                    self.shift(a + 1, a, (-d - slope) * 0.5);
                } else {
                    continue;
                }
                from = from.min(a.saturating_sub(1));
                to = to.max((a + 2).min(pairs));
            }
            if self.over_the_ends() {
                (from, to) = (0, pairs);
            }
            if from >= to {
                break;
            }
            (lo, hi) = (from, to);
        }
    }

    /// What lies too steeply round an end goes over it. Did any?
    fn over_the_ends(&mut self) -> bool {
        let n = self.h.len();
        let mut any = false;
        for c in (0..n).take_while(|&c| c < 40).chain((0..n).rev().take(40)) {
            if self.too_steep(c) && self.depth(c) > 0.0 {
                any = true;
                let k = if c < n / 2 { 0 } else { 1 };
                let grit = std::mem::take(&mut self.grit[c]).min(self.h[c]);
                self.spill[k] += std::mem::take(&mut self.h[c]) - grit;
                self.spill_sand[k] += std::mem::take(&mut self.sd[c]) + grit;
            }
        }
        any
    }

    /// Take column c down to `to`; what's taken joins (snow, sand).
    fn lower(&mut self, c: usize, to: f32, load: &mut (f32, f32)) {
        let off = (self.depth(c) - to).max(0.0);
        let water = self.damp[c] * off / self.depth(c).max(0.01);
        self.damp[c] -= water;
        self.wet_load += water;
        let snow = off.min(self.h[c]);
        let grit = self.grit_in(c, snow);
        self.grit[c] -= grit;
        self.h[c] -= snow;
        self.sd[c] -= off - snow;
        load.0 += snow - grit;
        load.1 += off - snow + grit;
    }

    /// The pointer pushes along from `from` to `to` (px along the edge).
    /// What it meets heaps up around it, the top a little ahead: snow can't
    /// stand as a wall, so it slopes down ahead and, as the top slides back
    /// over the pointer, behind it too. At most `most` high (then longer);
    /// what has no room before an end goes over it.
    fn shove(&mut self, from: f32, to: f32, slope: f32, most: f32) {
        let n = self.h.len() as i32;
        let dir = if to > from { 1 } else { -1 };
        let at = (to / COL as f32).floor() as i32;
        let tail = (from / COL as f32).floor() as i32;
        self.active = 2.5;
        let mut load = (0.0, 0.0);
        // A thin, uneven layer stays stuck to the edge.
        let seed = self.seed;
        let stuck = |c: i32| 0.5 + 0.7 * (c as f32 * 0.37 + seed).sin().max(0.0) * (c as f32 * 0.11).sin().abs();
        for c in at.min(tail).max(0)..=at.max(tail).min(n - 1) {
            self.lower(c as usize, stuck(c), &mut load);
        }
        // The heap's back, sloping down behind the pointer, comes along
        // (level snow there doesn't).
        let (reach, way) = std::mem::take(&mut self.back);
        for b in 1..=if way == dir { reach } else { 0 } {
            let c = tail - dir * b;
            if c >= 0 && c < n {
                self.lower(c as usize, stuck(c), &mut load);
            }
        }
        let k = if dir < 0 { 0 } else { 1 };
        if at < 0 || at >= n || self.too_steep(at as usize) && (at < n / 2) == (dir < 0) {
            // Pushed right off the end.
            self.spill[k] += load.0;
            self.spill_sand[k] += load.1;
            self.wet_load = 0.0;
            return;
        }
        // The columns it may lie on, by how far ahead of the pointer.
        let cols: Vec<(i32, usize)> = (-70..=n).map(|j| (j, at + dir * j)).filter(|&(_, c)| c >= 0 && c < n && !self.too_steep(c as usize)).map(|(j, c)| (j, c as usize)).collect();
        let ahead = cols.last().map_or(0, |v| v.0).max(0) as f32;
        let peak = |top: f32| 0.55 * top / slope;
        // Its shape: a rounded, slightly uneven crest with a slope each side.
        let shape = |top: f32, long: f32, j: i32, c: usize| {
            let (x, p) = (c as f32, peak(top));
            let j = j as f32;
            let away = if j < p { p - j } else { (j - p - long).max(0.0) };
            let bumps = 0.05 * (x * 0.31 + seed).sin() + 0.04 * (x * 0.83 + seed * 1.7).sin();
            top * (1.0 + bumps) - slope * ((away * away + 25.0).sqrt() - 5.0)
        };
        // Between the pointer and the top it's cut down to that shape; the
        // rest only gains. (How much more than what's there now.)
        let cut = |top: f32, j: i32| j >= 0 && (j as f32) < peak(top);
        let more = |top: f32, long: f32, p: &Pile| -> f32 {
            cols.iter()
                .map(|&(j, c)| {
                    let d = shape(top, long, j, c).max(0.5) - p.depth(c);
                    if cut(top, j) { d } else { d.max(0.0) }
                })
                .sum()
        };
        let all = load.0 + load.1;
        let find = |mut lo: f32, mut hi: f32, more: &dyn Fn(f32) -> f32| {
            if more(hi) > all {
                for _ in 0..18 {
                    let mid = (lo + hi) * 0.5;
                    if more(mid) > all { hi = mid } else { lo = mid }
                }
            }
            hi
        };
        // (Near an end it can only be as high as slopes down to it.)
        let highest = most.min(slope * ahead);
        let top = find(0.0, highest, &|t| more(t, 0.0, self));
        let far = (ahead - peak(top) - top / slope - 5.0).max(0.0);
        let long = if top >= highest { find(0.0, far, &|l| more(top, l, self)) } else { 0.0 };
        for &(j, c) in cols.iter().filter(|v| cut(top, v.0)) {
            self.lower(c, shape(top, long, j, c).max(0.5), &mut load);
        }
        let share = load.1 / (load.0 + load.1).max(0.001);
        let mut left = load.0 + load.1;
        let water = std::mem::take(&mut self.wet_load) / left.max(0.01);
        for &(j, c) in &cols {
            let add = (shape(top, long, j, c) - self.depth(c)).max(0.0).min(left);
            self.h[c] += add * (1.0 - share);
            self.sd[c] += add * share;
            self.damp[c] += add * water;
            left -= add;
            if j < 0 && add > 0.0 {
                self.back = (self.back.0.max(-j), dir);
            }
        }
        // (A rounding's worth stays; more had no room before the end.)
        if left > 2.0 {
            self.spill[k] += left * (1.0 - share);
            self.spill_sand[k] += left * share;
        }
    }

    fn resize(&mut self, width: i32) {
        let n = (width / COL + 1).max(1) as usize;
        if n == self.h.len() {
            return;
        }
        self.bead = Pile::beads(n, self.seed);
        self.h.resize(n, 0.0);
        self.sd.resize(n, 0.0);
        self.w.resize(n, 0.0);
        self.grit.resize(n, 0.0);
        self.damp.resize(n, 0.0);
    }

    /// How deep things can lie on column c: rounded down to nothing at the
    /// ends (and over a window's rounded corners), gently uneven between.
    fn cap(&self, c: usize, max: f32, scale: f32) -> f32 {
        let x = (self.x0 + c as i32 * COL) as f32;
        let wave = 0.74 + 0.26 * (0.6 * (x * 0.017 + self.seed).sin() + 0.4 * (x * 0.043 + self.seed * 2.3).sin());
        if !self.ends {
            return max * wave;
        }
        let from_end = (c.min(self.h.len() - 1 - c) as i32 * COL) as f32;
        // Windows' corners are rounded: it lies on the curve too, ever
        // thinner, until that's too steep to hold any.
        let steep = self.round * 0.3;
        let e = ((from_end - steep) / (self.round - steep + max.max(6.0 * scale) * 2.2)).clamp(0.0, 1.0);
        max * wave * (e * std::f32::consts::FRAC_PI_2).sin()
    }
    /// Have `caps` right for where it is now.
    fn know_caps(&mut self, scale: f32) {
        let now = (self.x0, self.round, scale);
        if self.caps[0].len() != self.h.len() || self.caps_for != now {
            self.caps = [SNOW_DEEP, SAND_DEEP].map(|max| (0..self.h.len()).map(|c| self.cap(c, max * scale, scale)).collect());
            self.caps_for = now;
        }
    }
    /// How far the edge curves down at column c (a window's rounded
    /// corner), and how near the end that is (1: past the curve).
    fn curve(&self, c: usize) -> (f32, f32) {
        let from_end = (c.min(self.h.len() - 1 - c) as i32 * COL) as f32 + COL as f32 * 0.5;
        if !self.ends || from_end >= self.round {
            return (0.0, 1.0);
        }
        let k = self.round - from_end;
        (self.round - (self.round * self.round - k * k).max(0.0).sqrt(), from_end / self.round)
    }
    fn col(&self, x: f32) -> Option<usize> {
        let c = (x as i32 - self.x0).div_euclid(COL);
        (c >= 0 && (c as usize) < self.h.len()).then_some(c as usize)
    }
    /// The surface at x: how far above the edge (sand, snow and water; less
    /// than nothing where a corner curves down).
    fn height(&self, x: f32) -> f32 {
        self.col(x).map(|c| self.sd[c] + self.h[c] + self.film(c) - self.curve(c).0).unwrap_or(0.0)
    }
    /// How high the water stands on column c. It's a film a pixel or three
    /// deep; the thinner it is, the more it draws together into beads.
    fn film(&self, c: usize) -> f32 {
        let w = self.w[c];
        if w < 0.12 {
            return 0.0;
        }
        let bead = self.bead[c];
        let thin = (1.0 - w / 2.5).max(0.0);
        ((0.9 + 0.5 * w) * (1.0 + bead * 1.1 * thin)).clamp(0.0, 5.0)
    }
    /// How far column c is from the end nearer to it, px.
    fn from_end(&self, c: usize) -> f32 {
        (c.min(self.h.len() - 1 - c) as i32 * COL) as f32
    }
    /// How steep what lies here stands (px a column).
    fn slope(&self) -> f32 {
        // (Every eighth column tells as much.)
        let some = |v: &[f32]| v.iter().step_by(8).sum::<f32>() * 8.0;
        let sand = some(&self.sd);
        if sand <= some(&self.h) {
            1.5
        } else if self.soaked > 0.1 * sand {
            WET_SLOPE
        } else {
            1.3
        }
    }
    /// Strong wind takes the top of what lies here along with it, column by
    /// column, and off the end it blows toward.
    fn blow(&mut self, dir: i32, amount: f32) {
        let n = self.h.len();
        let mut carried = (0.0, 0.0, 0.0);
        for k in 0..n {
            let c = if dir > 0 { k } else { n - 1 - k };
            // More from where it stands up into the wind than from a hollow.
            let up = c as i32 - dir * 3;
            let lee = if up >= 0 && (up as usize) < n { self.depth(up as usize) } else { 0.0 };
            let d = self.depth(c);
            let bite = amount * (d / (d + 1.5)) * (1.0 + (d - lee) * 0.12).clamp(0.4, 1.8) * (1.0 - 2.0 * self.soggy(c)).max(0.0);
            let snow = bite.min(self.h[c]);
            let sand = (bite - snow).min(self.sd[c]);
            let grit = self.grit_in(c, snow);
            self.grit[c] += carried.2 - grit;
            self.h[c] += carried.0 - snow;
            self.sd[c] += carried.1 - sand;
            carried = (snow, sand, grit);
        }
        let k = if dir < 0 { 0 } else { 1 };
        self.spill[k] += carried.0 - carried.2;
        self.spill_sand[k] += carried.1 + carried.2;
    }
    /// All that how it looks from x `from` to `to` depends on.
    fn look(&self, from: i32, to: i32, out: &mut Vec<f32>) {
        out.clear();
        let n = self.h.len() as i32;
        let (a, b) = ((from - self.x0).div_euclid(COL), (to - self.x0).div_euclid(COL));
        // (It's drawn smoothed over up to four columns each way.)
        let near = (a - 4).clamp(0, n) as usize..(b + 5).clamp(0, n) as usize;
        out.extend_from_slice(&self.h[near.clone()]);
        out.extend_from_slice(&self.sd[near.clone()]);
        if self.gritty {
            out.extend_from_slice(&self.grit[near.clone()]);
        }
        if self.soaked > 0.01 {
            out.extend_from_slice(&self.damp[near]);
        }
        // (Water is drawn in whole pixels: less than that doesn't show.)
        out.extend((a.clamp(0, n) as usize..b.clamp(0, n) as usize).map(|c| self.film_seen(c)));
    }

    /// The film on column c as drawn: thinning round a rounded corner.
    fn film_seen(&self, c: usize) -> f32 {
        let w = self.film(c);
        if w == 0.0 { 0.0 } else { (w * (0.45 + 0.55 * self.curve(c).1)).round() }
    }

    /// What lies on it from x `from` to `to` (no wider than a sprite's
    /// cell), its edge at y `edge`: columns alike side by side are one
    /// sprite.
    fn draw(&self, edge: f32, from: i32, to: i32, [sand, snow, water]: &mut [Vec<Sprite>; 3], out: &mut Vec<Sprite>) {
        // How soaked and how sandy the columns are, from four before the
        // first (its drawing looks that far each way).
        const NEAR: usize = TILE / COL as usize + 10;
        let n = self.h.len() as i32;
        let first = (from - self.x0).div_euclid(COL);
        let (mut wets, mut grits) = ([0.0f32; NEAR], [0.0f32; NEAR]);
        for (j, (wet, grit)) in wets.iter_mut().zip(&mut grits).enumerate() {
            let c = (first - 4 + j as i32).clamp(0, n - 1) as usize;
            if self.soaked > 0.01 {
                *wet = self.soggy(c);
            }
            if self.gritty && self.h[c] > 0.5 {
                *grit = (self.grit[c] / self.h[c]).min(1.0);
            }
        }
        let add = |list: &mut Vec<Sprite>, s: Sprite| {
            for l in list.iter_mut().rev().take(2) {
                let joined = Sprite { rect: D2D_RECT_F { left: l.rect.left, ..s.rect }, ..s };
                if l.rect.right == s.rect.left && (Sprite { rect: D2D_RECT_F { right: s.rect.right, ..l.rect }, ..*l }) == joined {
                    *l = joined;
                    return;
                }
            }
            list.push(s);
        };
        let mut x = from;
        while x + COL <= to {
            // Drawn a little smoothed (a soft surface, not spikes).
            let (h, sd, w) = self.col(x as f32).map_or((0.0, 0.0, 0.0), |c| {
                let at = |v: &Vec<f32>, i: usize| v.get(i).copied().unwrap_or(v[c]);
                let smooth = |v: &Vec<f32>| (at(v, c.wrapping_sub(2)) + 2.0 * at(v, c.wrapping_sub(1)) + 3.0 * v[c] + 2.0 * at(v, c + 1) + at(v, c + 2)) / 9.0;
                (smooth(&self.h), smooth(&self.sd), self.film(c))
            });
            // Over a window's rounded corner (Windows 11: 8 px) the edge
            // curves down, and the water follows it round, thinning, on
            // its way down the side.
            let (mut drop, mut thin) = (0.0, 1.0);
            if let Some(c) = self.col(x as f32) {
                let (d, near) = self.curve(c);
                drop = d;
                thin = 0.45 + 0.55 * near;
            }
            // (Snow and sand in quarters of a pixel, for a smooth
            // surface: the drift's top fades in.)
            let quarter = |v: f32| (v * 4.0).round() / 4.0;
            // Wet sand is darker, slush greyer, and sand shows in the
            // snow it fell on. (In steps, so still ones stay the same.)
            let (soggy, sandy) = self.col(x as f32).map_or((0.0, 0.0), |c| {
                let j = (c as i32 - first) as usize;
                let at = |v: &[f32; NEAR]| v[j..j + 9].iter().sum::<f32>() / 9.0;
                let (wet, grit) = (at(&wets), at(&grits));
                ((wet * 12.0).round() / 12.0, (grit * 12.0).round() / 12.0)
            });
            let mix = |a: [f32; 3], b: [f32; 3], k: f32| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
            let sand_rgb = mix(SAND, WET_SAND, soggy);
            let snow_rgb = mix(mix([1.0; 3], SAND, (sandy * 1.2).min(1.0)), SLUSH, soggy * 0.7);
            let (h, sd, w) = (quarter(h), quarter(sd), (w * thin).round());
            // (The snow's foot a little into the curve: no gap there.)
            let y = edge + drop.ceil();
            if sd >= 1.0 {
                add(sand, Sprite {
                    rect: D2D_RECT_F {
                        left: x as f32,
                        top: y - sd,
                        right: (x + COL) as f32,
                        bottom: y,
                    },
                    cell: Cell::Drift,
                    alpha: 1.0,
                    rgb: sand_rgb,
                    rot: 0.0,
                });
            }
            if h >= 1.0 {
                // On a slope each pixel has its own height, not each
                // column (steps would show).
                let next = self.col((x + COL) as f32).map_or(h + sd, |c| self.depth(c));
                let prev = self.col((x - COL) as f32).map_or(h + sd, |c| self.depth(c));
                let tilt = (next - prev) * 0.125;
                let foot = y - sd;
                let halves = if tilt.abs() >= 0.12 {
                    [Some((x as f32, x as f32 + 1.0, quarter(h - tilt))), Some((x as f32 + 1.0, x as f32 + 2.0, quarter(h + tilt)))]
                } else {
                    [Some((x as f32, (x + COL) as f32, h)), None]
                };
                for (left, right, h) in halves.into_iter().flatten().filter(|v| v.2 >= 0.5) {
                    // (A sprite fades in over its top eighth: a deep one
                    // is drawn in two, so its surface stays crisp.)
                    let top = foot - h;
                    let seam = (top + 14.0).floor();
                    let parts = if h > 18.0 { [Some((top, seam, Cell::Drift)), Some((seam, foot, Cell::Solid))] } else { [Some((top, foot, Cell::Drift)), None] };
                    for (top, bottom, cell) in parts.into_iter().flatten() {
                        add(snow, Sprite { rgb: snow_rgb, ..Sprite::new(D2D_RECT_F { left, top, right, bottom }, cell, 1.0) });
                    }
                }
            }
            if w >= 1.0 {
                let base = (edge - sd - h + drop).round();
                add(water, Sprite {
                    rect: D2D_RECT_F {
                        left: x as f32,
                        top: base - w,
                        right: (x + COL) as f32,
                        bottom: base,
                    },
                    cell: Cell::Film,
                    alpha: 0.8,
                    rgb: WATER,
                    rot: 0.0,
                });
            }
            x += COL;
        }
        out.clear();
        out.append(sand);
        out.append(snow);
        out.append(water);
    }
    fn col_x(&self, c: usize) -> f32 {
        (self.x0 + c as i32 * COL) as f32
    }
}

/// What lies on a pile that goes, as loose things where they lay.
fn shed(p: &Pile, loose: &mut Vec<(Kind, f32, f32)>) {
    for c in 0..p.h.len() {
        if p.h[c] >= 1.0 && c % 3 == 0 {
            loose.push((Kind::Snow, p.col_x(c), p.y as f32 - p.h[c]));
        }
        if p.sd[c] >= 1.0 && c % 4 == 0 {
            loose.push((Kind::Sand, p.col_x(c), p.y as f32 - p.sd[c]));
        }
    }
}

/// The wind setting.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Wind {
    Still,
    /// A breeze blowing this way (-1 to the left, 1 to the right).
    Breeze(f32),
    /// Strong gusts that turn about now and then.
    Storm,
}

/// How deep snow and sand lie at most (px at 96 dpi).
const SNOW_DEEP: f32 = 14.0;
/// How long a petal or leaf that has lain long enough takes to fade (seconds).
const FADE: f32 = 4.0;
const SAND_DEEP: f32 = 10.0;
/// How steep wet sand stands (px a column: 45 degrees; dry sand 33).
const WET_SLOPE: f32 = 2.0;

/// How often water on the edges is moved on, seconds.
const FLOW: f32 = 1.0 / 30.0;

/// Heights the wind is worked out at each step, and how far past the
/// screen's top and bottom they reach (px).
const WINDS: usize = 64;
const WIND_OVER: f32 = 100.0;

/// What lies on a ledge, as sprites: in pieces one screen tile wide, each
/// kept until something on it changes. (Most of the time nothing does, and
/// working it out anew was much of the work.)
#[derive(Default)]
struct Strip {
    key: [i64; 9],
    pieces: Vec<Piece>,
}
#[derive(Default)]
struct Piece {
    /// What it was made from.
    from: Vec<f32>,
    sprites: Vec<Sprite>,
}

/// How many of each are kept falling.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Counts {
    pub snow: usize,
    pub rain: usize,
    pub petals: usize,
    pub leaves: usize,
    pub sand: usize,
}

impl Counts {
    fn total(&self) -> usize {
        self.snow + self.rain + self.petals + self.leaves + self.sand
    }
    /// What slot i (one of the kept-falling ones) is.
    fn kind_of(&self, i: usize) -> Kind {
        let mut k = i;
        for (n, kind) in [
            (self.snow, Kind::Snow),
            (self.rain, Kind::Rain),
            (self.petals, Kind::Petal),
            (self.leaves, Kind::Leaf),
            (self.sand, Kind::Sand),
        ] {
            if k < n {
                return kind;
            }
            k -= n;
        }
        Kind::Snow
    }
}

pub struct Options {
    /// Draw falling things only over the desktop (default), or over
    /// everything.
    pub around: bool,
    /// Things settle and build up on edges.
    pub build_up: bool,
    pub wind: Wind,
    /// The pointer stirs things (and pressing on an edge scoops it).
    pub pointer: bool,
}

/// The pointer this frame (overlay pixels): where, how fast, whether the
/// button is down, and whether it was just pressed.
#[derive(Clone, Copy, Default)]
pub struct Pointer {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub down: bool,
    pub pressed: bool,
}

pub struct World {
    pub w: f32,
    pub h: f32,
    scale: f32,
    /// Slots kept falling, by kind (see Counts); the rest are for
    /// splashes, drips and things knocked loose.
    counts: Counts,
    steady: usize,
    kind: Vec<Kind>,
    x: Vec<f32>,
    y: Vec<f32>,
    vx: Vec<f32>,
    vy: Vec<f32>,
    size: Vec<f32>,
    phase: Vec<f32>,
    /// Turned (petals, leaves), radians.
    rot: Vec<f32>,
    /// Its own falling speed through still air (terminal velocity): drag
    /// brings it back to this after any push.
    term: Vec<f32>,
    /// Seconds left (splashes, ripples, things resting).
    life: Vec<f32>,
    /// How far back it falls (0 nearest .. 1): see Ledge::depth.
    z: Vec<f32>,
    /// Which colour (leaves; sand: 1 is wet).
    hue: Vec<u8>,
    alive: Vec<bool>,
    /// Lying on an edge (petals, leaves): whose, and how far along it.
    rest: Vec<bool>,
    free: Vec<u32>,
    /// Touching a window's side: the x it slides down at, and where that
    /// side ends (NaN: not touching).
    hug_x: Vec<f32>,
    hug_end: Vec<f32>,
    /// Which way is away from that side (-1 left, 1 right), whose side (or
    /// edge, resting) it is, how far out from it (or along it) this one
    /// sits, and how long it still clings (seconds).
    hug_out: Vec<f32>,
    hug_owner: Vec<isize>,
    hug_off: Vec<f32>,
    hug_left: Vec<f32>,
    /// Sliding round a window's corner: how far round, radians from its top
    /// (NaN: not; hug_owner and hug_out tell which corner).
    roll: Vec<f32>,
    /// A lump that came off an edge: heavier than a flake, it falls straight.
    lump: Vec<bool>,
    piles: HashMap<isize, Pile>,
    rng: Rng,
    t: f32,
    melt_at: f32,
    flow_due: f32,
    /// When the wind next moves what lies on the edges.
    drift_at: f32,
    pub opt: Options,
    pub pointer: Option<Pointer>,
    sprites: Vec<Sprite>,
    /// The wind now, from above the screen to below it (`air`).
    winds: [f32; WINDS],
    /// What lies on each ledge as it was last listed (`strips`), and whether
    /// anything seen was moving then.
    strips: Vec<Strip>,
    seen_moving: bool,
    /// For the spike report.
    pub landings: u64,
    pub shakes: u64,
    pub touches: u64,
    pub splashes: u64,
    pub runs: u64,
    pub scoops: u64,
}

impl World {
    pub fn new(counts: Counts, w: f32, h: f32, scale: f32, opt: Options) -> World {
        let steady = counts.total();
        let n = steady + counts.snow / 2 + counts.rain * 4 + (counts.petals + counts.leaves) * 2 + counts.sand / 2 + 160;
        let mut wd = World {
            w,
            h,
            scale,
            counts,
            steady,
            kind: vec![Kind::Snow; n],
            x: vec![0.0; n],
            y: vec![0.0; n],
            vx: vec![0.0; n],
            vy: vec![0.0; n],
            size: vec![0.0; n],
            phase: vec![0.0; n],
            rot: vec![0.0; n],
            term: vec![0.0; n],
            life: vec![0.0; n],
            z: vec![0.0; n],
            hue: vec![0; n],
            alive: vec![false; n],
            rest: vec![false; n],
            free: (steady as u32..n as u32).rev().collect(),
            hug_x: vec![f32::NAN; n],
            hug_end: vec![0.0; n],
            hug_out: vec![0.0; n],
            hug_owner: vec![0; n],
            hug_off: vec![0.0; n],
            hug_left: vec![0.0; n],
            roll: vec![f32::NAN; n],
            lump: vec![false; n],
            piles: HashMap::new(),
            rng: Rng(0x9e37_79b9),
            t: 0.0,
            melt_at: 3.0,
            flow_due: 0.0,
            drift_at: 0.0,
            opt,
            pointer: None,
            sprites: Vec::new(),
            winds: [0.0; WINDS],
            strips: Vec::new(),
            seen_moving: true,
            landings: 0,
            shakes: 0,
            touches: 0,
            splashes: 0,
            runs: 0,
            scoops: 0,
        };
        wd.blow_on();
        for i in 0..steady {
            wd.spawn_top(i);
            // Start spread over the screen, not all at the top.
            wd.x[i] = wd.rng.range(0.0, w);
            wd.y[i] = wd.rng.range(-h * 0.5, h);
        }
        wd
    }

    /// The same world with other counts or options: what has settled stays,
    /// and what's falling falls on (only what was added or taken away
    /// changes).
    pub fn remade(mut self, counts: Counts, opt: Options) -> World {
        let settles = opt.build_up;
        let mut wd = if counts == self.counts {
            self.opt = opt;
            self
        } else {
            let mut wd = World::new(counts, self.w, self.h, self.scale, opt);
            wd.t = self.t;
            wd.melt_at = self.melt_at;
            wd.drift_at = self.drift_at;
            wd.piles = std::mem::take(&mut self.piles);
            // Each kind's own, as many as there's still room for.
            for kind in [Kind::Snow, Kind::Rain, Kind::Petal, Kind::Leaf, Kind::Sand] {
                let old = (0..self.steady).filter(|&i| self.kind[i] == kind);
                let new: Vec<usize> = (0..wd.steady).filter(|&i| wd.kind[i] == kind).collect();
                for (i, k) in old.zip(new) {
                    wd.take_from(k, &self, i);
                }
            }
            // (And the petals and leaves lying about.)
            for i in (self.steady..self.x.len()).filter(|&i| self.alive[i] && self.rest[i]) {
                if (0..wd.steady).any(|k| wd.kind[k] == self.kind[i]) {
                    let Some(k) = wd.free.pop() else { break };
                    wd.take_from(k as usize, &self, i);
                    wd.kind[k as usize] = self.kind[i];
                    wd.alive[k as usize] = true;
                }
            }
            wd
        };
        wd.blow_on();
        // (Sand in the air falls as the new wind lets it.)
        for i in 0..wd.steady {
            if wd.kind[i] == Kind::Sand {
                wd.term[i] = wd.sand_pace(wd.size[i]);
            }
        }
        if !settles {
            wd.let_go();
        }
        wd
    }

    /// Slot k becomes what slot i of another world was.
    fn take_from(&mut self, k: usize, o: &World, i: usize) {
        self.x[k] = o.x[i];
        self.y[k] = o.y[i];
        self.vx[k] = o.vx[i];
        self.vy[k] = o.vy[i];
        self.size[k] = o.size[i];
        self.phase[k] = o.phase[i];
        self.rot[k] = o.rot[i];
        self.term[k] = o.term[i];
        self.life[k] = o.life[i];
        self.z[k] = o.z[i];
        self.hue[k] = o.hue[i];
        self.rest[k] = o.rest[i];
        self.hug_x[k] = o.hug_x[i];
        self.hug_end[k] = o.hug_end[i];
        self.hug_out[k] = o.hug_out[i];
        self.hug_owner[k] = o.hug_owner[i];
        self.hug_off[k] = o.hug_off[i];
        self.hug_left[k] = o.hug_left[i];
    }

    /// Settling was switched off: what lies on the edges falls.
    fn let_go(&mut self) {
        let mut loose: Vec<(Kind, f32, f32)> = Vec::new();
        for (_, p) in self.piles.drain() {
            shed(&p, &mut loose);
        }
        self.drop_loose(loose);
        for i in 0..self.x.len() {
            if self.alive[i] && self.rest[i] {
                self.unrest(i, 0.0, 20.0 * self.scale);
            }
        }
    }

    /// Things set loose from a pile start falling.
    fn drop_loose(&mut self, loose: Vec<(Kind, f32, f32)>) {
        // (Evenly from all along it when there's more than there's room for.)
        let step = loose.len().div_ceil(300).max(1);
        for (kind, x, y) in loose.into_iter().step_by(step) {
            let vx = self.rng.range(-30.0, 30.0) * self.scale;
            let vy = self.rng.range(10.0, 40.0) * self.scale;
            self.spawn_loose(kind, x, y, vx, vy);
        }
    }

    /// Falls past every edge and side: nothing settles, or it's among those
    /// falling in front of the windows (when they do).
    fn passes(&self, i: usize) -> bool {
        !self.opt.build_up || (!self.opt.around && self.z[i] < IN_FRONT)
    }

    /// The air's sideways speed at height y (px/s).
    fn air(&self, y: f32) -> f32 {
        let at = ((y + WIND_OVER) * (WINDS - 1) as f32 / (self.h + 2.0 * WIND_OVER)).clamp(0.0, (WINDS - 1) as f32);
        let i = (at as usize).min(WINDS - 2);
        self.winds[i] + (self.winds[i + 1] - self.winds[i]) * (at - i as f32)
    }

    /// The wind at this moment, once for all that falls through it.
    fn blow_on(&mut self) {
        for i in 0..WINDS {
            self.winds[i] = if self.opt.wind == Wind::Still {
                0.0
            } else {
                self.wind_at(i as f32 / (WINDS - 1) as f32 * (self.h + 2.0 * WIND_OVER) - WIND_OVER)
            };
        }
    }

    /// The wind at height y, in gusts.
    fn wind_at(&self, y: f32) -> f32 {
        let t = self.t;
        let base = match self.opt.wind {
            Wind::Still => 0.0,
            Wind::Breeze(d) => d * 0.4 * 260.0,
            // Strong, turning about every minute or so.
            Wind::Storm => 260.0 * (t * 0.05).sin().signum() * (0.6 + 0.4 * (t * 0.05).sin().abs().sqrt()),
        } * self.scale;
        let gusty = if self.opt.wind == Wind::Storm { 1.6 } else { 1.0 };
        let gust = 1.0 + gusty * (0.35 * (t * 0.31).sin() + 0.2 * (t * 1.7 + y * 0.003).sin() + 0.1 * (t * 4.1 + y * 0.011).sin());
        base * gust
    }

    /// How strong the wind is, 0 (still) to 1 (a storm).
    fn strength(&self) -> f32 {
        match self.opt.wind {
            Wind::Still => 0.0,
            Wind::Breeze(d) => (d.abs() * 0.4).min(1.0),
            Wind::Storm => 1.0,
        }
    }

    /// How fast a grain of sand falls: straight down in still air (it's
    /// heavy for its size); the stronger the wind, the longer it's held up.
    fn sand_pace(&mut self, size: f32) -> f32 {
        let held = self.strength().sqrt();
        let still = sand_falls(size / self.scale);
        (still + (20.0 - still) * held) * self.rng.range(0.9, 1.1) * self.scale
    }

    fn spawn_top(&mut self, i: usize) {
        let kind = self.counts.kind_of(i);
        self.kind[i] = kind;
        let air = self.air(0.0);
        let s = self.scale;
        self.rot[i] = 0.0;
        self.rest[i] = false;
        self.life[i] = 0.0;
        match kind {
            Kind::Rain => {
                // Drops of 1-4 mm, as many of each size as fall in steady
                // rain (Marshall and Palmer: the bigger, the fewer by far),
                // each at its own measured speed (Atlas: 4 m/s at 1 mm,
                // 6.5 at 2, levelling off near 9).
                let mm = (1.0 - (1.0 - self.rng.next()).max(1e-6).ln() / 2.9).min(4.0);
                self.size[i] = (0.45 + 0.25 * mm) * s;
                self.vy[i] = (9.65 - 10.3 * (-0.6 * mm).exp()) * METRE * s;
            }
            Kind::Petal => {
                self.size[i] = self.rng.range(7.0, 11.0) * s;
                self.vy[i] = self.rng.range(55.0, 85.0) * s;
                self.rot[i] = self.rng.range(-1.0, 1.0);
            }
            Kind::Leaf => {
                self.size[i] = self.rng.range(13.0, 21.0) * s;
                self.vy[i] = self.rng.range(85.0, 130.0) * s;
                self.hue[i] = (self.rng.next() * LEAVES.len() as f32) as u8 % LEAVES.len() as u8;
                self.rot[i] = self.rng.range(-3.0, 3.0);
            }
            Kind::Sand => {
                self.size[i] = self.rng.range(1.4, 2.4) * s;
                self.vy[i] = self.sand_pace(self.size[i]);
            }
            _ => {
                // Many small flakes, few big ones (as measured in snowfall:
                // the number drops off exponentially with size). Each its
                // own shape, so a little faster or slower than its size says.
                let d = (3.5 - (1.0 - self.rng.next()).max(1e-6).ln() * 2.5).min(11.0);
                self.size[i] = d * s;
                self.vy[i] = snow_falls(d) * self.rng.range(0.85, 1.15) * s;
            }
        }
        // In the rain the rest is wet and heavy: snow comes down as sleet,
        // the dust is washed out of the air, petals and leaves drop sooner.
        if self.counts.rain > 0 {
            self.vy[i] *= match kind {
                Kind::Snow => 1.5,
                Kind::Sand => 1.7,
                Kind::Petal | Kind::Leaf => 1.35,
                _ => 1.0,
            };
        }
        self.term[i] = self.vy[i];
        self.vx[i] = air;
        {
            // In over the top, or with the wind over the side it comes from:
            // as many through each as the air carries through it, so they
            // fall evenly all over the screen.
            let (top, side) = (self.vy[i] * self.w, air.abs() * self.h);
            if self.rng.next() * (top + side) < side {
                let out = self.size[i] * 2.0 + self.rng.range(0.0, 40.0) * s;
                self.x[i] = if air > 0.0 { -out } else { self.w + out };
                self.y[i] = self.rng.range(0.0, 1.0) * self.h;
            } else {
                self.x[i] = self.rng.range(-0.02, 1.02) * self.w;
                self.y[i] = -self.size[i] * 4.0 - self.rng.range(0.0, 60.0) * s;
            }
        }
        self.phase[i] = self.rng.range(0.0, 6.28);
        self.z[i] = self.rng.next();
        self.alive[i] = true;
        self.hug_x[i] = f32::NAN;
        self.roll[i] = f32::NAN;
        self.lump[i] = false;
    }

    /// A new loose particle (snow off an edge, a splash, a drip), if
    /// there's room.
    #[allow(clippy::too_many_arguments)]
    fn spawn(&mut self, kind: Kind, x: f32, y: f32, vx: f32, vy: f32, size: f32, life: f32) -> Option<usize> {
        let i = self.free.pop()? as usize;
        self.kind[i] = kind;
        self.x[i] = x;
        self.y[i] = y;
        self.vx[i] = vx;
        self.vy[i] = vy;
        self.size[i] = size;
        self.life[i] = life;
        self.term[i] = vy.max(0.0);
        self.rot[i] = 0.0;
        self.rest[i] = false;
        self.phase[i] = self.rng.range(0.0, 6.28);
        // (Things knocked off an edge start at its depth or nearer, so they
        // land on what's below.)
        self.z[i] = 1.0;
        self.alive[i] = true;
        self.hug_x[i] = f32::NAN;
        self.roll[i] = f32::NAN;
        self.lump[i] = false;
        self.hue[i] = 0;
        Some(i)
    }

    /// Snow (or sand) set loose: thrown, then falling as it normally does.
    fn spawn_loose(&mut self, kind: Kind, x: f32, y: f32, vx: f32, vy: f32) {
        let s = match kind {
            Kind::Sand => self.rng.range(1.4, 2.4),
            _ => self.rng.range(3.0, 6.0),
        } * self.scale;
        // Thrown up: it rises and falls back (as Spray does) until it's
        // falling at its own pace again.
        let life = if vy < 0.0 { 0.6 } else { 0.0 };
        if let Some(i) = self.spawn(kind, x, y, vx, vy, s, life) {
            self.hue[i] = 0;
            self.term[i] = if kind == Kind::Sand { self.sand_pace(s) } else { self.pace(kind, s) };
        }
    }

    fn kill(&mut self, i: usize) {
        if i < self.steady {
            self.spawn_top(i);
        } else if self.alive[i] {
            self.alive[i] = false;
            self.free.push(i as u32);
        }
    }

    /// Water starting down a window's side at (x, y) (or dropping, where
    /// there's no side to run down).
    fn run_down(&mut self, scene: &Scene, owner: isize, face: f32, x: f32, y: f32) {
        let wall = scene
            .walls
            .iter()
            .find(|w| w.owner == owner && w.face as f32 == face && y + 2.0 >= w.y0 as f32 && y < w.y1 as f32)
            .copied();
        let size = self.rng.range(1.8, 3.2) * self.scale;
        match wall {
            Some(wl) => {
                let off = size * 0.4;
                let hx = wl.x as f32 + face * off;
                let speed = self.runs_at(size);
                if let Some(i) = self.spawn(Kind::Runner, hx, y.max(wl.y0 as f32), 0.0, speed, size, 0.0) {
                    self.hug_x[i] = hx;
                    self.hug_end[i] = wl.y1 as f32;
                    self.hug_out[i] = face;
                    self.hug_owner[i] = owner;
                    self.hug_off[i] = off;
                    self.runs += 1;
                    if let Some(p) = self.piles.get_mut(&owner) {
                        let k = if face < 0.0 { 0 } else { 1 };
                        p.sides[k] = (p.sides[k] + 1.0).min(12.0);
                    }
                }
            }
            None => {
                self.spawn(
                    Kind::Drip,
                    x + face * 2.0,
                    y,
                    face * 10.0 * self.scale,
                    30.0 * self.scale,
                    size,
                    0.0,
                );
            }
        }
    }

    /// A drop landing at (x, y) on `owner`'s edge (or loose water hitting
    /// it): its water stays, rain melts snow there, and it splashes.
    /// How hard it lands: 0 just joins the water, 1 is a middling drop.
    fn splash(&mut self, owner: Option<isize>, x: f32, y: f32, vx: f32, hard: f32) {
        let scale = self.scale;
        if let Some(p) = owner.and_then(|o| self.piles.get_mut(&o))
            && let Some(c) = p.col(x)
        {
            // Rain (a few degrees above freezing) melts settled snow a
            // little at a time.
            let melt = p.h[c].min(0.06 * scale);
            p.h[c] -= melt;
            let add = (if hard > 0.0 { 0.45 } else { 0.2 }) * scale + melt * 0.3;
            p.w[c] = (p.w[c] + add).min(5.0 * scale);
            p.wet += add;
        }
        if hard <= 0.0 {
            return;
        }
        self.splashes += 1;
        // The crown of a splash: a few droplets thrown up and outward in a
        // small, even ring around where it landed, falling back at once;
        // and a ripple spreading on the water. A small drop has little
        // energy to spare: a droplet or two, or only the ripple.
        let n = ((3.0 + self.rng.next() * 2.5) * hard.min(1.5)) as usize;
        let up = self.rng.range(0.8, 1.15) * hard.clamp(0.6, 1.3).sqrt();
        for k in 0..n {
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            let dvx = side * self.rng.range(20.0, 60.0) * scale + vx * 0.08;
            let dvy = -self.rng.range(150.0, 230.0) * scale * up;
            let s = self.rng.range(1.2, 2.0) * scale;
            self.spawn(Kind::Spray, x, y - 1.0, dvx, dvy, s, 0.35);
        }
        let ring = self.rng.range(12.0, 18.0) * hard.clamp(0.5, 1.4).sqrt() * scale;
        self.spawn(Kind::Ring, x, y, 0.0, 0.0, ring, 0.3);
    }

    /// Windows changed: piles follow their windows, are shaken off by a
    /// fast drag, and fall when their window goes.
    pub fn sync(&mut self, scene: &Scene) {
        let now = Instant::now();
        let mut keep: Vec<isize> = Vec::new();
        let mut loose: Vec<(Kind, f32, f32)> = Vec::new();
        for s in &scene.seen {
            keep.push(s.owner);
            let (x0, y, width) = (s.rect.left, s.rect.top, s.rect.right - s.rect.left);
            match self.piles.get_mut(&s.owner) {
                None => {
                    self.piles
                        .insert(s.owner, Pile::new(x0, y, width, true, (s.owner as u32 % 977) as f32));
                }
                Some(p) => {
                    let (dx, dy) = ((x0 & !1) - p.at.0, y - p.at.1);
                    if dx != 0 || dy != 0 {
                        let secs = now.duration_since(p.when).as_secs_f32().max(0.016);
                        let speed = ((dx * dx + dy * dy) as f32).sqrt() / secs;
                        if speed > SHAKE {
                            self.shakes += 1;
                            for c in 0..p.h.len() {
                                let x = p.col_x(c);
                                if p.h[c] >= 1.0 && c % 2 == 0 {
                                    loose.push((Kind::Snow, x, p.y as f32 - p.h[c]));
                                }
                                if p.sd[c] >= 1.0 && c % 3 == 0 {
                                    loose.push((Kind::Sand, x, p.y as f32 - p.sd[c]));
                                }
                                p.h[c] = 0.0;
                                p.sd[c] = 0.0;
                                p.w[c] = 0.0;
                            }
                            p.wet = 0.0;
                        }
                        p.x0 = x0 & !1;
                        p.y = y;
                        p.at = (p.x0, y);
                        p.moved = Some(now);
                    }
                    p.when = now;
                    p.resize(width);
                }
            }
            if let Some(p) = self.piles.get_mut(&s.owner) {
                p.round = s.round * self.scale;
                p.span = (x0 as f32, (x0 + width) as f32);
            }
        }
        // Bars: a pile as wide as what can be seen of them.
        for l in &scene.ledges {
            if keep.contains(&l.owner) {
                continue;
            }
            keep.push(l.owner);
            let (mut x0, mut x1) = (l.x0, l.x1);
            for m in scene.ledges.iter().filter(|m| m.owner == l.owner) {
                x0 = x0.min(m.x0);
                x1 = x1.max(m.x1);
            }
            let owner = l.owner;
            let fresh = || Pile::new(x0, l.y, x1 - x0, true, (owner as u32 % 977) as f32);
            let p = self.piles.entry(owner).or_insert_with(fresh);
            // Moved or resized (a bar sliding, a window now covering part
            // of it): start again there.
            if p.x0 != x0 & !1 || p.h.len() != ((x1 - x0) / COL + 1).max(1) as usize {
                *p = fresh();
            }
            p.y = l.y;
        }
        // Gone (closed, minimized): what lay on it falls.
        let gone: Vec<isize> = self.piles.keys().filter(|k| !keep.contains(k)).copied().collect();
        for k in &gone {
            if let Some(p) = self.piles.remove(k) {
                shed(&p, &mut loose);
            }
        }
        for i in 0..self.x.len() {
            if !self.alive[i] {
                continue;
            }
            // Resting petals and leaves go with their edge, or fall with it.
            if self.rest[i] {
                match self.piles.get(&self.hug_owner[i]) {
                    Some(p) => {
                        self.x[i] = p.x0 as f32 + self.hug_off[i];
                        self.y[i] = self.lie_at(i, p, self.x[i]);
                    }
                    None => self.unrest(i, 0.0, 20.0 * self.scale),
                }
                continue;
            }
            // Things on a side go with it when its window moves, and fall
            // free when that side is gone (closed, covered, moved away).
            if self.hug_x[i].is_nan() {
                continue;
            }
            let (owner, face, y) = (self.hug_owner[i], self.hug_out[i], self.y[i]);
            match scene
                .walls
                .iter()
                .find(|w| w.owner == owner && w.face as f32 == face && y >= w.y0 as f32 && y < w.y1 as f32)
            {
                Some(w) => {
                    self.hug_x[i] = w.x as f32 + face * self.hug_off[i];
                    self.x[i] = self.hug_x[i];
                    self.hug_end[i] = w.y1 as f32;
                }
                None => {
                    self.hug_x[i] = f32::NAN;
                    if self.kind[i] == Kind::Runner {
                        self.kind[i] = Kind::Drip;
                    }
                }
            }
        }
        self.drop_loose(loose);
    }

    /// A resting petal or leaf lifted off its edge.
    fn unrest(&mut self, i: usize, vx: f32, vy: f32) {
        self.rest[i] = false;
        self.vx[i] = vx;
        self.vy[i] = vy;
        // Thrown up: it rises and falls back before it falls at its own
        // pace again.
        self.life[i] = if vy < 0.0 { 0.6 } else { 0.0 };
        self.z[i] = 1.0;
    }

    /// How fast a thing of this kind and size falls through still air.
    fn pace(&self, kind: Kind, size: f32) -> f32 {
        let s = self.scale;
        match kind {
            Kind::Petal => 70.0 * s,
            Kind::Leaf => 110.0 * s,
            _ => snow_falls(size / s) * s,
        }
    }

    /// Add a little snow (or sand) at x on `owner`'s pile; it slides down to
    /// where it rests, and off the end of the edge if it reaches one. Snow
    /// on water melts in, or soaks it up as slush.
    fn settle(&mut self, owner: isize, x: f32, sand: bool) {
        let scale = self.scale;
        let (amount, slope) = if sand { (0.5 * scale, 1.3 * scale) } else { (0.8 * scale, 1.5 * scale) };
        {
            let Some(p) = self.piles.get_mut(&owner) else { return };
            let Some(mut c) = p.col(x) else { return };
            if !sand {
                // In standing water it melts away; on a thin film it soaks
                // the water up and lies there as slush.
                if p.w[c] > 2.5 * scale {
                    p.w[c] = (p.w[c] + 0.1 * scale).min(5.0 * scale);
                    p.wet += 0.1 * scale;
                    return;
                }
                let soak = p.w[c].min(0.5 * scale);
                p.w[c] -= soak;
                p.wet = (p.wet - soak).max(0.0);
            }
            p.know_caps(scale);
            let n = p.h.len();
            let depth = |p: &Pile, c: usize| p.h[c] + p.sd[c];
            // (Wet sand sticks together: it stands steeper.)
            let slope = if sand && p.soggy(c) > 0.3 { WET_SLOPE * scale } else { slope };
            // Slide down to where it rests.
            for _ in 0..12 {
                let here = depth(p, c);
                let left = if c > 0 { Some(depth(p, c - 1)) } else { None };
                let right = if c + 1 < n { Some(depth(p, c + 1)) } else { None };
                let go = match (left, right) {
                    (Some(l), Some(r)) if l.min(r) + slope < here => Some(if l < r { c - 1 } else { c + 1 }),
                    (Some(l), _) if l + slope < here => Some(c - 1),
                    (_, Some(r)) if r + slope < here => Some(c + 1),
                    _ => None,
                };
                match go {
                    Some(m) => c = m,
                    None => break,
                }
            }
            // Full there: it slips along toward the nearer end, settling
            // where there's room, and off the edge if there's none.
            let step: isize = if c < n / 2 { -1 } else { 1 };
            let mut placed = false;
            let mut at_end = false;
            for _ in 0..n {
                if depth(p, c) + amount <= p.caps[sand as usize][c] {
                    if sand && p.h[c] > 1.0 {
                        // On snow it lies in it: sandy snow (the sand is
                        // left when that melts).
                        p.h[c] += amount;
                        p.grit[c] += amount;
                        p.gritty = true;
                    } else if sand {
                        p.sd[c] += amount;
                    } else {
                        p.h[c] += amount;
                    }
                    placed = true;
                    break;
                }
                let next = c as isize + step;
                if next < 0 || next >= n as isize {
                    at_end = true;
                    break;
                }
                c = next as usize;
            }
            // Full all the way to the end: it pushes what's there outward.
            // Now and then a flake slips off; once enough has built up, the
            // end lets go and slides (`tumble`).
            if !placed && at_end && p.ends {
                let k = if step < 0 { 0 } else { 1 };
                p.push[k] += amount;
                if self.rng.next() < 0.08 {
                    if sand { p.spill_sand[k] += amount * 2.0 } else { p.spill[k] += amount * 2.0 }
                }
            }
        }
    }

    /// Settled snow and sand on the move: ends sliding off under the push of
    /// what lands behind them, heaps slumping, and all that goes over an end
    /// falling from there.
    fn tumble(&mut self, dt: f32) {
        let scale = self.scale;
        let mut fall: Vec<(Kind, isize, f32, f32, f32, bool, f32)> = Vec::new();
        for (&owner, p) in self.piles.iter_mut() {
            let n = p.h.len();
            for k in 0..2 {
                if p.push[k] >= p.limit[k] * scale {
                    p.push[k] = 0.0;
                    p.limit[k] = self.rng.range(35.0, 130.0);
                    p.slide[k] = (self.rng.range(0.6, 1.2), self.rng.range(45.0, 130.0) * scale);
                }
                p.fling[k] *= 1.0 - (dt / 0.3).min(1.0);
                // A hill right by an end has nothing to hold it there: it
                // slumps, and pours over until it's low.
                let by = ((110.0 * scale / COL as f32) as usize).min(n / 2);
                let (high, at) = (0..by).map(|j| (p.depth(if k == 0 { j } else { n - 1 - j }), j)).fold((0.0, 0), |a, b| if b.0 > a.0 { b } else { a });
                if high > 20.0 * scale && p.slide[k].0 <= 0.0 {
                    p.slide[k] = (0.35, (at * COL as usize) as f32 + high * 1.6);
                }
                if p.slide[k].0 <= 0.0 {
                    continue;
                }
                p.slide[k].0 -= dt;
                p.active = p.active.max(0.8);
                // Everything near the end moves toward it, the end first.
                let cols = ((p.slide[k].1 / COL as f32) as usize).min(n / 2);
                for j in 1..cols {
                    let near = 1.0 - j as f32 / cols as f32;
                    let part = (95.0 * scale * (0.3 + 0.7 * near) * dt / COL as f32).min(0.9);
                    let (a, b) = if k == 0 { (j, j - 1) } else { (n - 1 - j, n - j) };
                    let amount = p.depth(a) * part;
                    p.shift(a, b, amount);
                }
                p.over_the_ends();
            }
            if p.active > 0.0 {
                p.active -= dt;
                p.relax(p.slope() * scale);
            }
            // Over the ends: lumps of all sizes, a few at a time (bigger
            // when much goes at once). Each starts where the snow stops on
            // the corner's curve, and slides round it (`round_corner`).
            for k in 0..2 {
                let out = if k == 0 { -1.0 } else { 1.0 };
                let soggy = p.wet > 0.01 || p.soaked > 1.0;
                for sand in [false, true] {
                    let left = if sand { &mut p.spill_sand[k] } else { &mut p.spill[k] };
                    let much = *left > 120.0 * scale;
                    let most = 1 + (*left / (if sand { 9.0 } else { 25.0 } * scale)) as usize;
                    for _ in 0..most.min(if sand { 14 } else { 6 }) {
                        if *left < 0.8 * scale {
                            break;
                        }
                        let part = if sand && much { self.rng.range(1.5, 5.0) } else if sand { self.rng.range(0.8, 2.6) } else if much { self.rng.range(3.0, 9.0) } else { self.rng.range(1.5, 5.0) };
                        *left -= part * scale;
                        fall.push((if sand { Kind::Sand } else { Kind::Snow }, owner, out, part, {
                            // (Most of it right on the surface.)
                            let k = self.rng.next();
                            k * k * if much { 8.0 } else { 1.5 }
                        }, soggy, p.fling[k]));
                    }
                    *left = left.max(0.0);
                }
            }
        }
        for (kind, owner, out, part, lift, soggy, fling) in fall {
            // As fast as it was pushed, or as it slid.
            let speed = self.rng.range(25.0, 110.0) * scale + fling * self.rng.range(0.25, 1.0);
            let size = if kind == Kind::Sand { self.rng.range(1.5, 2.8) * if soggy { 1.35 } else { 1.0 } } else { 1.6 + part * self.rng.range(0.6, 0.9) } * scale;
            let start = if fling > 100.0 * scale { self.rng.range(0.3, 0.8) } else { self.rng.range(0.6, 0.85) };
            if let Some(i) = self.spawn(kind, 0.0, 0.0, 0.0, speed, size, 0.0) {
                self.term[i] = self.rng.range(130.0, 420.0) * scale;
                self.lump[i] = true;
                self.hue[i] = soggy as u8;
                self.roll[i] = start;
                self.hug_owner[i] = owner;
                self.hug_out[i] = out;
                // (Much at once is a layer some lumps deep.)
                self.hug_off[i] = lift * scale;
                self.round_corner(i, 0.0);
            }
        }
    }

    /// A lump sliding round its window's corner, faster as it steepens, then
    /// falling along the window's side.
    fn round_corner(&mut self, i: usize, dt: f32) {
        let out = self.hug_out[i];
        let Some(p) = self.piles.get(&self.hug_owner[i]) else {
            self.roll[i] = f32::NAN;
            return;
        };
        let end = if out < 0.0 { p.span.0 } else { p.span.1 };
        let round = p.round.max(1.0);
        self.vy[i] += GRAVITY * 0.4 * self.scale * self.roll[i].sin() * dt;
        self.roll[i] += self.vy[i] / round * dt;
        let a = self.roll[i].min(std::f32::consts::FRAC_PI_2);
        // (It lies on the surface, by half its size.)
        let flat = matches!(self.kind[i], Kind::Petal | Kind::Leaf);
        let r = round + self.size[i] * if flat { 0.14 } else { 0.4 } + self.hug_off[i];
        self.x[i] = end + out * (a.sin() * r - round);
        self.y[i] = p.y as f32 + round - a.cos() * r;
        if flat {
            // Lying on the curve, tipping over with it.
            self.rot[i] = std::f32::consts::FRAC_PI_2 + out * a;
        }
        // Too fast to follow the curve any more, it leaves it, flying on the
        // way it was going (some hold on longer than others; water clings
        // all the way round).
        let hold = GRAVITY * 0.4 * self.scale * round * a.cos() * (0.8 + self.phase[i] * 0.25);
        if self.roll[i] >= std::f32::consts::FRAC_PI_2 {
            self.roll[i] = f32::NAN;
            self.vx[i] = out * self.rng.range(0.0, 20.0) * self.scale;
        } else if self.kind[i] != Kind::Runner && self.vy[i] * self.vy[i] > hold {
            let v = self.vy[i];
            self.roll[i] = f32::NAN;
            self.vx[i] = out * v * a.cos();
            self.vy[i] = v * a.sin();
        }
    }

    /// In the notch of air a window's rounded corner leaves in its
    /// rectangle (so, not over the window).
    fn by_corner(&self, i: usize) -> bool {
        let Some(p) = self.piles.get(&self.hug_owner[i]) else { return false };
        let (x, y) = (self.x[i], self.y[i]);
        let dx = (p.span.0 + p.round - x).max(x - (p.span.1 - p.round));
        let dy = p.y as f32 + p.round - y;
        // (A hair inside still counts: one fluttering off it isn't hidden.)
        dx > 0.0 && dy > 0.0 && dx <= p.round && dy <= p.round * 3.0 && dx * dx + dy * dy >= (p.round - 1.0).max(0.0).powi(2)
    }

    /// A petal or leaf slipping off an edge's end, round its corner, from
    /// where it lies on the curve.
    fn slip_off(&mut self, i: usize, owner: isize, out: f32, speed: f32) {
        let Some(p) = self.piles.get(&owner) else { return };
        let (end, round) = (if out < 0.0 { p.span.0 } else { p.span.1 }, p.round.max(1.0));
        let along = (1.0 - (end - self.x[i]) * out / round).clamp(0.05, 0.95);
        self.rest[i] = false;
        self.life[i] = 0.0;
        self.z[i] = 1.0;
        self.roll[i] = along.asin();
        self.hug_owner[i] = owner;
        self.hug_out[i] = out;
        self.hug_off[i] = 0.0;
        self.vy[i] = 25.0 * self.scale + speed;
        self.round_corner(i, 0.0);
    }

    /// Water that has come round a corner runs on down the window's side
    /// (or drops, where there's none).
    fn cling(&mut self, i: usize, scene: &Scene) {
        let (owner, face, y) = (self.hug_owner[i], self.hug_out[i], self.y[i]);
        let wall = scene.walls.iter().find(|w| w.owner == owner && w.face as f32 == face && y + 2.0 >= w.y0 as f32 && y < w.y1 as f32);
        match wall {
            Some(wl) => {
                // (Right on the surface: water clings.)
                let off = self.size[i] * 0.4;
                self.hug_x[i] = wl.x as f32 + face * off;
                self.x[i] = self.hug_x[i];
                self.hug_end[i] = wl.y1 as f32;
                self.hug_off[i] = off;
                self.vy[i] = self.term[i];
                self.runs += 1;
                if let Some(p) = self.piles.get_mut(&owner) {
                    let k = if face < 0.0 { 0 } else { 1 };
                    p.sides[k] = (p.sides[k] + 1.0).min(12.0);
                }
            }
            None => {
                self.kind[i] = Kind::Drip;
                self.vx[i] = face * 6.0 * self.scale;
            }
        }
    }

    /// Water leaving an edge's end: round its corner first.
    fn run_over(&mut self, owner: isize, face: f32, much: f32) {
        let scale = self.scale;
        let size = (1.5 + much * 0.45) * scale;
        let start = self.rng.range(0.35, 0.6);
        if let Some(i) = self.spawn(Kind::Runner, 0.0, 0.0, 0.0, 30.0 * scale, size, 0.0) {
            self.term[i] = self.runs_at(size);
            self.roll[i] = start;
            self.hug_owner[i] = owner;
            self.hug_out[i] = face;
            self.hug_off[i] = 0.0;
            // (Where its trail starts: from the corner on.)
            self.life[i] = 0.0;
            self.round_corner(i, 0.0);
        }
    }

    /// How fast a drop runs down a side: the bigger, the faster.
    fn runs_at(&mut self, size: f32) -> f32 {
        let d = size / self.scale;
        (30.0 + d * d * 16.0) * self.rng.range(0.8, 1.2) * self.scale
    }

    /// Strong wind blows settled snow and sand along the edges.
    fn drift(&mut self) {
        if self.t < self.drift_at {
            return;
        }
        self.drift_at = self.t + 0.1;
        let (air, scale) = (self.air(0.0), self.scale);
        let over = air.abs() / scale - 150.0;
        if over <= 0.0 {
            return;
        }
        let mut loose: Vec<(Kind, f32, f32)> = Vec::new();
        for p in self.piles.values_mut() {
            let most = (0..p.h.len()).map(|c| p.depth(c)).fold(0.0, f32::max);
            if most < 0.5 {
                continue;
            }
            p.blow(air.signum() as i32, (over * 0.1).min(10.0) * scale);
            p.over_the_ends();
            // Some of it flies: a haze of grains just over the surface.
            if self.rng.next() < (over / 150.0).min(0.8) {
                let c = (self.rng.next() * p.h.len() as f32) as usize % p.h.len();
                if p.depth(c) > 2.0 && p.soggy(c) < 0.3 {
                    let kind = if p.h[c] > 1.0 { Kind::Snow } else { Kind::Sand };
                    loose.push((kind, p.col_x(c), p.y as f32 - p.depth(c) - 1.0));
                }
            }
        }
        for (kind, x, y) in loose {
            let vy = -self.rng.range(20.0, 90.0) * scale;
            let size = self.rng.range(1.5, 2.6) * scale;
            if let Some(i) = self.spawn(kind, x, y, air * 0.6, vy, size, 0.5) {
                self.term[i] = self.rng.range(20.0, 60.0) * scale;
            }
        }
    }

    /// Where a petal or leaf lying at x rests: on what's there, and on those
    /// already lying there.
    fn lie_at(&self, i: usize, p: &Pile, x: f32) -> f32 {
        // (What falls after it covers it: it stays at the level it lay on.)
        let top = p.height(x).min(self.hug_left[i]);
        p.y as f32 - top - self.size[i] * 0.12 - self.hug_end[i]
    }

    /// How high those lying at x (but for i) are stacked.
    fn stacked(&self, i: usize, owner: isize, off: f32) -> f32 {
        let near = (0..self.x.len()).filter(|&k| k != i && self.alive[k] && self.rest[k] && self.hug_owner[k] == owner && (self.hug_off[k] - off).abs() < self.size[k] * 0.45).count();
        (near as f32 * 1.4).min(6.0 + (near as f32).sqrt() * 1.6) * self.scale
    }

    /// The pointer moving along an edge pushes the snow and sand there ahead
    /// of it, into a heap.
    fn plow(&mut self, scene: &Scene) {
        let pt = self.pointer.filter(|_| self.opt.pointer);
        let scale = self.scale;
        let mut powder: Vec<(Kind, f32, f32, f32)> = Vec::new();
        let mut swept: Vec<(isize, f32, f32, f32)> = Vec::new();
        let mut spray: Vec<(f32, f32, f32, f32)> = Vec::new();
        for (&owner, p) in self.piles.iter_mut() {
            let was = p.rel.take();
            if was.is_none() {
                p.back = (0, 0);
            }
            let Some(pt) = pt else { continue };
            // (Dragging the window itself: its snow goes along instead.)
            if p.moved.is_some_and(|t| t.elapsed().as_millis() < 250) {
                continue;
            }
            let y = p.y as f32;
            let mut rel = pt.x - p.x0 as f32;
            let width = (p.h.len() as i32 * COL) as f32;
            // (Fast, it's past the end in one step: it pushed all the way.)
            if was.is_some() && pt.vx.abs() > pt.vy.abs() {
                rel = rel.clamp(-10.0 * scale, width + 10.0 * scale);
            }
            // Held down, it stays in the snow though the hand wavers.
            let held = pt.down && was.is_some();
            let c = ((rel / COL as f32) as i32).clamp(0, p.h.len() as i32 - 1) as usize;
            let deep = (c.saturating_sub(14)..(c + 15).min(p.h.len())).map(|c| p.depth(c)).fold(0.0, f32::max);
            let above = if held { 80.0 * scale } else { deep + 8.0 * scale };
            let below = if held { 30.0 } else { 7.0 } * scale;
            if rel < -12.0 * scale || rel > width + 12.0 * scale || pt.y < y - above || pt.y > y + below {
                continue;
            }
            if was.is_none() && !scene.ledges.iter().any(|l| l.owner == owner && pt.x >= l.x0 as f32 - 12.0 * scale && pt.x <= l.x1 as f32 + 12.0 * scale) {
                continue;
            }
            p.rel = Some(rel);
            // (Merely crossing the edge, up or down, leaves it be.)
            let Some(from) = was.filter(|w| (rel - w).abs() >= 0.5 && (pt.down || pt.vx.abs() > pt.vy.abs())) else {
                continue;
            };
            let dir = (rel - from).signum();
            let k = if dir < 0.0 { 0 } else { 1 };
            p.fling[k] = p.fling[k].max(pt.vx.abs().min(800.0 * scale));
            swept.push((owner, from, rel, pt.vx));
            // Water: wiped along ahead of it, and over the end.
            if p.wet > 0.01 {
                let n = p.w.len() as i32;
                let (a, b) = ((from / COL as f32) as i32, (rel / COL as f32) as i32);
                let mut load = 0.0;
                for c in a.min(b).max(0)..=a.max(b).min(n - 1) {
                    load += std::mem::take(&mut p.w[c as usize]);
                }
                if load > 1.5 * scale && pt.vx.abs() > 250.0 * scale {
                    let (vx, vy) = (pt.vx.clamp(-900.0 * scale, 900.0 * scale) * self.rng.range(0.2, 0.6), -self.rng.range(60.0, 200.0) * scale);
                    spray.push((pt.x + dir * 4.0 * scale, y - 2.0 * scale, vx, vy));
                }
                for j in 1..=12 {
                    let c = b + dir as i32 * j;
                    if c < 0 || c >= n {
                        // Over the end: thrown off it when it's fast.
                        let end = if dir < 0.0 { p.span.0 } else { p.span.1 };
                        while load > 0.6 * scale && pt.vx.abs() > 200.0 * scale && spray.len() < 24 {
                            load -= 1.2 * scale;
                            let vx = pt.vx.clamp(-800.0 * scale, 800.0 * scale) * self.rng.range(0.2, 0.9);
                            spray.push((end + dir * 2.0 * scale, y + self.rng.range(0.0, 0.4) * p.round, vx, -self.rng.range(0.0, 70.0) * scale));
                        }
                        p.gather[k] += load.max(0.0);
                        load = 0.0;
                        break;
                    }
                    let add = (load / (13 - j) as f32).min((5.0 * scale - p.w[c as usize]).max(0.0));
                    p.w[c as usize] += add;
                    load -= add;
                }
                // (More than the edge can hold: it goes over the front.)
                p.gather[if dir < 0.0 { 0 } else { 1 }] += load * 0.3;
            }
            if !(0..p.h.len()).any(|c| p.depth(c) > 0.0) {
                continue;
            }
            p.shove(from, rel, p.slope() * scale, 58.0 * scale);
            // Its top is always coming down: lumps roll off it, most back
            // over the pointer, and pushed fast some fly ahead.
            let fast = (pt.vx.abs() / (900.0 * scale)).min(1.0);
            let c = (rel / COL as f32) as i32;
            let (top, off) = (-6..34).filter_map(|j| {
                let c = (c + dir as i32 * j).max(0) as usize;
                (c < p.h.len()).then(|| (p.depth(c), j))
            }).fold((0.0, 0), |a, b| if b.0 > a.0 { b } else { a });
            if top > 14.0 * scale {
                for _ in 0..(0.35 + fast * 1.3 + self.rng.next()) as usize {
                    let x = pt.x + dir * (off * COL) as f32 + self.rng.range(-5.0, 5.0) * scale;
                    let vx = if self.rng.next() < 0.6 { -dir * self.rng.range(20.0, 90.0) * scale } else { dir * self.rng.range(0.1, 0.35) * pt.vx.abs().min(500.0 * scale) };
                    let at = p.h.get((c + dir as i32 * off).max(0) as usize).copied().unwrap_or(0.0);
                    powder.push((if at > 0.5 { Kind::Snow } else { Kind::Sand }, x, y - top - 1.0 * scale, vx));
                }
            }
        }
        for (x, y, vx, vy) in spray {
            let s = self.rng.range(1.3, 2.4) * scale;
            self.spawn(Kind::Spray, x, y, vx, vy, s, 0.9);
        }
        // Petals and leaves in its way: slid along ahead of it, gathering
        // and turning; pushed fast, some fly up.
        for (owner, from, to, vx) in swept {
            let dir = (to - from).signum();
            let (a, b) = (from.min(to) - 7.0 * scale, from.max(to) + 7.0 * scale);
            for i in 0..self.x.len() {
                if !self.alive[i] || !self.rest[i] || self.hug_owner[i] != owner || self.hug_off[i] < a || self.hug_off[i] > b {
                    continue;
                }
                if vx.abs() > 700.0 * scale && self.rng.next() < 0.12 {
                    let (k, up) = (self.rng.range(0.15, 0.45), self.rng.range(60.0, 190.0) * scale);
                    self.unrest(i, vx.clamp(-1500.0 * scale, 1500.0 * scale) * k, -up);
                    continue;
                }
                // (The more there are, the longer and higher their heap.)
                let high = self.stacked(i, owner, to + dir * 14.0 * scale);
                let off = to + dir * (self.rng.range(7.0, 20.0) * scale + high * self.rng.range(0.0, 1.5));
                self.hug_end[i] = high * self.rng.next();
                self.rot[i] += dir * self.rng.range(-0.05, 0.12);
                self.rot[i] = self.rot[i].clamp(1.1, 2.05);
                let speed = vx.abs().min(800.0 * scale) * self.rng.range(0.3, 1.0);
                self.slide_to(i, owner, off, speed);
            }
        }
        for (kind, x, y, vx) in powder {
            let vy = -self.rng.range(20.0, 120.0) * scale;
            let size = if kind == Kind::Sand { self.rng.range(1.4, 2.6) } else { self.rng.range(2.0, 4.5) } * scale;
            if let Some(i) = self.spawn(kind, x, y, vx, vy, size, 0.6) {
                self.term[i] = self.rng.range(90.0, 220.0) * scale;
            }
            self.scoops += 1;
        }
    }

    /// A resting petal or leaf slid along to `off`, over the end if that's
    /// past it.
    fn slide_to(&mut self, i: usize, owner: isize, off: f32, speed: f32) {
        let Some(p) = self.piles.get(&owner) else { return };
        let x = p.x0 as f32 + off;
        let out = if x < p.span.0 + p.round { -1.0 } else if x > p.span.1 - p.round { 1.0 } else { 0.0 };
        self.hug_off[i] = off;
        self.x[i] = x;
        if out != 0.0 {
            self.slip_off(i, owner, out, speed);
            return;
        }
        self.hug_left[i] = p.height(x);
        self.y[i] = self.lie_at(i, p, x);
    }

    /// A petal or leaf coming to rest on an edge at x.
    fn lie_down(&mut self, i: usize, owner: isize, x: f32) {
        let Some(p) = self.piles.get(&owner) else { return };
        // On a rounded corner it doesn't stay: it slides off round it.
        let Some(c) = p.col(x) else { return };
        if p.ends && p.from_end(c) < p.round {
            let out = if c < p.h.len() / 2 { -1.0 } else { 1.0 };
            self.slip_off(i, owner, out, 0.0);
            return;
        }
        let off = x - p.x0 as f32;
        let lift = self.stacked(i, owner, off);
        self.rest[i] = true;
        self.hug_owner[i] = owner;
        self.hug_left[i] = p.height(x);
        self.hug_off[i] = off;
        self.hug_end[i] = lift;
        self.x[i] = x;
        self.y[i] = self.lie_at(i, &self.piles[&owner], x);
        // Lying nearly flat.
        self.rot[i] = std::f32::consts::FRAC_PI_2 + self.rng.range(-0.25, 0.25);
        self.life[i] = if self.kind[i] == Kind::Petal {
            self.rng.range(25.0, 50.0)
        } else {
            self.rng.range(40.0, 90.0)
        };
    }

    /// One of the kept-falling slots has come to rest: what lies there takes a
    /// slot of its own, and a new one falls in its place. (Else, with all of
    /// them lying on the taskbar, nothing fell until they had faded.) With
    /// enough lying about, the one longest there starts to fade.
    fn lies(&mut self, i: usize) {
        let kind = self.kind[i];
        let most = if kind == Kind::Petal { self.counts.petals } else { self.counts.leaves };
        let (mut lying, mut oldest, mut fading, mut faintest) = (0, None, 0, None);
        for k in 0..self.x.len() {
            if k == i || !self.alive[k] || !self.rest[k] || self.kind[k] != kind {
                continue;
            }
            let (count, first) = if self.life[k] > FADE { (&mut lying, &mut oldest) } else { (&mut fading, &mut faintest) };
            *count += 1;
            if first.is_none_or(|o: usize| self.life[k] < self.life[o]) {
                *first = Some(k);
            }
        }
        if let Some(o) = oldest.filter(|_| lying >= most) {
            self.life[o] = FADE;
        }
        // (A storm lifts and drops them faster than they fade.)
        if let Some(o) = faintest.filter(|&o| fading > most && o >= self.steady) {
            self.rest[o] = false;
            self.kill(o);
        }
        if i >= self.steady {
            return;
        }
        if let Some(k) = self.free.pop() {
            let k = k as usize;
            macro_rules! same {
                ($($f:ident),*) => { $(self.$f[k] = self.$f[i];)* };
            }
            same!(kind, x, y, vx, vy, size, phase, rot, term, life, z, hue, alive, rest, hug_x, hug_end, hug_out, hug_owner, hug_off, hug_left, roll, lump);
        }
        self.spawn_top(i);
    }

    /// Water on the edges: it spreads (levelling out), dries slowly, melts
    /// the snow it lies on, and runs off the ends. What gathers at an end
    /// becomes a drop once it's heavy enough to leave.
    fn flow(&mut self, dt: f32) {
        let scale = self.scale;
        let mut leave: Vec<(isize, f32, f32)> = Vec::new();
        let wind = (self.air(0.0) / (260.0 * scale)).clamp(-1.0, 1.0);
        for (&owner, p) in self.piles.iter_mut() {
            let dry_sides = 1.0 - (0.06 * dt).min(1.0);
            p.sides.iter_mut().for_each(|v| *v *= dry_sides);
            if p.wet <= 0.01 && p.soaked <= 0.01 {
                continue;
            }
            let n = p.w.len();
            // Spreading: water moves toward lower water (a few passes).
            for _ in 0..2 {
                for c in 0..n.saturating_sub(1) {
                    let f = 0.22 * (p.w[c] - p.w[c + 1]);
                    p.w[c] -= f;
                    p.w[c + 1] += f;
                }
            }
            // The wind pushes it along.
            if wind != 0.0 && n > 1 {
                for k in 0..n - 1 {
                    let (a, b) = if wind > 0.0 { (n - 2 - k, n - 1 - k) } else { (k + 1, k) };
                    let f = p.w[a] * (wind.abs() * 60.0 * dt).min(0.5);
                    p.w[a] -= f;
                    p.w[b] += f;
                }
            }
            // Water running over sand carries a little along to the ends.
            if p.wet > 0.01 {
                for c in 1..n.saturating_sub(1) {
                    if p.sd[c] > 0.5 && p.h[c] < 0.5 && p.w[c] > 0.8 * scale {
                        let to = if c < n / 2 { c - 1 } else { c + 1 };
                        let wash = (p.w[c] * 0.25 * dt).min(p.sd[c]);
                        p.sd[c] -= wash;
                        p.sd[to] += wash;
                    }
                }
                p.over_the_ends();
            }
            // Drying, and melting the snow under it.
            let dry = 1.0 - (0.04 * dt).min(1.0);
            // What's soaked up creeps on into the drier snow and sand beside it.
            if p.soaked > 0.01 {
                for _ in 0..3 {
                    let mut b = p.soaks(0);
                    for c in 0..n - 1 {
                        let a = b;
                        b = p.soaks(c + 1);
                        if a > 0.1 && b > 0.1 {
                            let f = (p.damp[c] / a - p.damp[c + 1] / b) * a.min(b) * (12.0 * dt).min(0.4);
                            p.damp[c] -= f;
                            p.damp[c + 1] += f;
                        }
                    }
                }
            }
            let (mut total, mut soaked) = (0.0, 0.0);
            for c in 0..n {
                // Snow and sand soak it up until they're full; soaked snow
                // melts, soaked sand is slowly washed along.
                let take = (p.w[c] * (4.0 * dt).min(1.0)).min((p.soaks(c) - p.damp[c]).max(0.0));
                p.w[c] -= take;
                p.damp[c] = ((p.damp[c] + take) * (1.0 - 0.025 * dt)).min(p.soaks(c));
                soaked += p.damp[c];
                let melt = ((p.w[c] + p.damp[c]) * 0.02 * dt).min(p.h[c]);
                p.h[c] -= melt;
                p.w[c] = (p.w[c] * dry + melt * 0.2).min(5.0 * scale);
                total += p.w[c];
            }
            // Off the ends (over the rounded corners).
            if p.ends && n > 2 {
                for (k, c) in [(0usize, 0usize), (1, n - 1)] {
                    let d = ((p.w[c] - 0.15 * scale) * 0.5).max(0.0);
                    p.w[c] -= d;
                    p.gather[k] += d;
                    // A drop's worth, more or less: it goes.
                    if p.gather[k] >= p.drop[k] * scale {
                        p.gather[k] -= p.drop[k] * scale;
                        leave.push((owner, if k == 0 { -1.0 } else { 1.0 }, p.drop[k]));
                        let r = self.rng.next();
                        p.drop[k] = 1.0 + 4.0 * r * r;
                    }
                }
            }
            p.wet = total;
            p.soaked = soaked;
        }
        for (owner, face, much) in leave {
            self.run_over(owner, face, much);
        }
    }

    /// The pointer stirs the air and what's on the edges.
    fn stir(&mut self, dt: f32) {
        let Some(pt) = self.pointer.filter(|_| self.opt.pointer) else {
            return;
        };
        let scale = self.scale;
        let reach = 46.0 * scale;
        let speed = (pt.vx * pt.vx + pt.vy * pt.vy).sqrt();
        // Its wake: things near it are carried along (light things more).
        if speed > 30.0 * scale {
            let (pvx, pvy) = (
                pt.vx.clamp(-2500.0 * scale, 2500.0 * scale),
                pt.vy.clamp(-2500.0 * scale, 2500.0 * scale),
            );
            for i in 0..self.x.len() {
                if !self.alive[i] || self.rest[i] || !self.hug_x[i].is_nan() {
                    continue;
                }
                let (dx, dy) = (self.x[i] - pt.x, self.y[i] - pt.y);
                let d = (dx * dx + dy * dy).sqrt();
                if d >= reach {
                    continue;
                }
                let k = (1.0 - d / reach) * (dt * 8.0).min(1.0);
                let carry = match self.kind[i] {
                    // (What just came off an edge falls where it left it.)
                    _ if self.lump[i] => 0.0,
                    Kind::Snow | Kind::Sand => 0.9,
                    Kind::Petal => 0.8,
                    Kind::Leaf => 0.6,
                    Kind::Rain | Kind::Drip | Kind::Spray => 0.15,
                    _ => 0.0,
                };
                self.vx[i] += pvx * k * carry;
                self.x[i] += pvx * k * carry * dt;
                if !matches!(self.kind[i], Kind::Rain) {
                    self.vy[i] += pvy * k * carry * 0.5;
                }
            }
        }
        // Rain hits it: a drop breaks on it, and under it it's dry.
        let mut broke: Vec<(f32, f32, f32)> = Vec::new();
        for i in 0..self.x.len() {
            if !self.alive[i] || self.kind[i] != Kind::Rain {
                continue;
            }
            // (The arrow: its tip, and what's right and below of it.)
            let (dx, dy) = (self.x[i] - pt.x, self.y[i] - pt.y);
            if dx < -2.0 * scale || dx > 12.0 * scale {
                continue;
            }
            let edge = dx.max(0.0);
            if dy >= edge && dy <= edge + self.vy[i] * dt + 2.0 {
                broke.push((self.x[i], pt.y + edge, self.vx[i]));
                self.kill(i);
            }
        }
        for (x, y, vx) in broke {
            for k in 0..3 {
                let side = if k % 2 == 0 { -1.0 } else { 1.0 };
                let (dvx, dvy) = (side * self.rng.range(30.0, 90.0) * scale + vx * 0.1, -self.rng.range(70.0, 170.0) * scale);
                let s = self.rng.range(1.2, 2.0) * scale;
                self.spawn(Kind::Spray, x, y - 1.0, dvx, dvy, s, 0.4);
            }
        }
        // A click in the air: a gust out from it.
        if pt.pressed {
            let reach = 140.0 * scale;
            for i in 0..self.x.len() {
                if !self.alive[i] || matches!(self.kind[i], Kind::Ring | Kind::Runner) {
                    continue;
                }
                let (dx, dy) = (self.x[i] - pt.x, self.y[i] - pt.y);
                let d = (dx * dx + dy * dy).sqrt().max(1.0);
                if d >= reach {
                    continue;
                }
                let push = (1.0 - d / reach) * 420.0 * scale;
                if self.rest[i] {
                    self.unrest(i, dx / d * push * 0.6, -push * 0.5);
                } else if self.hug_x[i].is_nan() && self.kind[i] != Kind::Rain {
                    self.vx[i] += dx / d * push;
                    self.vy[i] += dy / d * push * 0.6;
                }
            }
        }
        // Pressed on an edge: a petal or leaf there is flicked up.
        if pt.down && pt.pressed {
            let scoop = 12.0 * scale;
            // Resting petals and leaves under it are lifted.
            for i in 0..self.x.len() {
                if self.alive[i] && self.rest[i] && (self.x[i] - pt.x).abs() < scoop * 1.5 && (self.y[i] - pt.y).abs() < 24.0 * scale {
                    let vx = pt.vx * 0.5 + self.rng.range(-30.0, 30.0) * scale;
                    let vy = -self.rng.range(60.0, 160.0) * scale;
                    self.unrest(i, vx, vy);
                }
            }
        }
    }

    /// Advance by dt seconds.
    pub fn step(&mut self, dt: f32, scene: &Scene) {
        self.t += dt;
        self.blow_on();
        let scale = self.scale;
        // Settled snow melts very slowly (it doesn't stay for ever after
        // the snow stops); sand stays.
        if self.t >= self.melt_at {
            self.melt_at = self.t + 3.0;
            let m = 0.05 * scale;
            for p in self.piles.values_mut() {
                p.h.iter_mut().for_each(|h| *h = (*h - m).max(0.0));
                // A heap settles, bit by bit, to what snow lies like.
                for c in 0..p.h.len() {
                    let over = p.depth(c) - p.cap(c, SNOW_DEEP * scale, scale);
                    if over > 0.0 {
                        p.h[c] = (p.h[c] - over * 0.05).max(0.0);
                    }
                }
            }
        }
        // (Water spreads in steps of its own, as fast at any frame rate.)
        self.flow_due += dt;
        while self.flow_due > FLOW * 0.9 {
            self.flow_due -= FLOW;
            self.flow(FLOW);
        }
        for p in self.piles.values_mut().filter(|p| p.gritty) {
            p.gritty = p.grit.iter().any(|g| *g > 0.0);
            for c in 0..p.h.len() {
                // Snow gone from round its sand: the sand is left.
                if p.grit[c] > p.h[c] {
                    p.sd[c] += p.grit[c];
                    p.grit[c] = 0.0;
                    p.h[c] = 0.0;
                }
            }
        }
        self.drift();
        self.stir(dt);
        self.plow(scene);
        self.tumble(dt);
        let mut landed: Vec<(isize, f32, bool, f32)> = Vec::new();
        let mut lie: Vec<(usize, isize, f32)> = Vec::new();
        let mut hits: Vec<(Option<isize>, f32, f32, f32, f32)> = Vec::new();
        let mut down: Vec<(isize, f32, f32, f32)> = Vec::new();
        for i in 0..self.x.len() {
            if !self.alive[i] {
                continue;
            }
            let kind = self.kind[i];
            let (px, py) = (self.x[i], self.y[i]);
            let passes = self.passes(i);
            if self.rest[i] {
                // Lying on an edge: a while, then gone (fading); a strong
                // gust lifts it off.
                self.life[i] -= dt;
                let air = self.air(py);
                let owner = self.hug_owner[i];
                // On what's under it now; wet, it sticks there.
                let mut wet = false;
                if let Some(p) = self.piles.get(&owner) {
                    let mut float = 0.0;
                    if let Some(c) = p.col(px) {
                        // (Buried, the wind doesn't reach it either.)
                        wet = p.w[c] > 0.4 * scale || p.soggy(c) > 0.5 || p.height(px) > self.hug_left[i] + 5.0 * scale;
                        // Deep water carries it along toward the end.
                        if p.w[c] > 1.6 * scale {
                            float = if c < p.h.len() / 2 { -7.0 } else { 7.0 } * scale;
                        }
                    }
                    self.y[i] = self.lie_at(i, p, px);
                    if float != 0.0 {
                        self.slide_to(i, owner, self.hug_off[i] + float * dt, 0.0);
                        if !self.rest[i] {
                            continue;
                        }
                    }
                }
                // The wind slides it along in little starts, each its own,
                // and off the end.
                if !wet && air.abs() > 60.0 * scale && (self.t * 0.9 + self.phase[i] * 3.0).sin() > 0.35 {
                    let k = if kind == Kind::Petal { 0.22 } else { 0.15 };
                    self.slide_to(i, owner, self.hug_off[i] + air * k * dt, air.abs() * 0.3);
                    if !self.rest[i] {
                        continue;
                    }
                }
                if !wet && air.abs() > 150.0 * scale && self.rng.next() < dt * 0.4 * (air.abs() / (260.0 * scale)) {
                    let up = self.rng.range(40.0, 110.0) * scale;
                    self.unrest(i, air * 0.6, -up);
                } else if self.life[i] <= 0.0 {
                    self.rest[i] = false;
                    self.kill(i);
                }
                continue;
            }
            if !self.roll[i].is_nan() {
                self.round_corner(i, dt);
                if kind == Kind::Runner && self.roll[i].is_nan() {
                    self.cling(i, scene);
                }
                continue;
            }
            match kind {
                Kind::Ring => {
                    self.life[i] -= dt;
                    if self.life[i] <= 0.0 {
                        self.kill(i);
                    }
                    continue;
                }
                Kind::Runner => {
                    // Running down the side in little stick-slip surges.
                    let surge = 0.35 + 0.65 * (self.t * 5.0 + self.phase[i]).sin().abs();
                    self.x[i] = self.hug_x[i];
                    let run = self.vy[i] * surge * dt;
                    self.y[i] += run;
                    // The wet trail it draws behind it.
                    self.life[i] = (self.life[i] + run).min(self.size[i] * 10.0);
                    // The bottom corner: it drops.
                    if self.y[i] >= self.hug_end[i] {
                        self.kind[i] = Kind::Drip;
                        self.hug_x[i] = f32::NAN;
                        self.life[i] = 0.0;
                        self.vx[i] = self.hug_out[i] * 4.0 * scale;
                        self.vy[i] = 40.0 * scale;
                    }
                    continue;
                }
                _ => {}
            }
            if kind == Kind::Snow && !self.hug_x[i].is_nan() {
                // Stuck: sliding down the side in little stick-slip steps
                // (held by the surface, slower than falling).
                let wobble = (self.t * 3.0 + self.phase[i]).sin() * 0.35 + 0.65;
                self.x[i] = self.hug_x[i];
                self.y[i] += self.vy[i] * 0.45 * wobble * dt;
                self.hug_left[i] -= dt;
                // Let go (or past the side's bottom corner): falling again.
                if self.y[i] >= self.hug_end[i] || self.hug_left[i] <= 0.0 {
                    self.vx[i] = self.air(self.y[i]);
                    self.hug_x[i] = f32::NAN;
                }
            } else {
                let air = self.air(py);
                let mut boost = 0.0f32;
                let mut fall = self.vy[i];
                // Thrown up (scooped, gusted): rising and falling back
                // before it falls at its own pace again.
                let thrown = matches!(kind, Kind::Snow | Kind::Sand | Kind::Petal | Kind::Leaf) && self.life[i] > 0.0;
                if thrown {
                    self.life[i] -= dt;
                    // (A grain is heavy enough to feel nearly all of it;
                    // the air holds the lighter things back.)
                    self.vy[i] += GRAVITY * if kind == Kind::Sand { 1.0 } else { 0.5 } * scale * dt;
                    if self.vy[i] > self.term[i] {
                        self.life[i] = 0.0;
                    }
                    fall = self.vy[i];
                } else if matches!(kind, Kind::Snow | Kind::Sand | Kind::Petal | Kind::Leaf) {
                    // Drag: back to its own falling speed after a push.
                    let tau = if kind == Kind::Sand { (self.term[i] / (GRAVITY * scale)).max(0.05) } else { 0.35 };
                    self.vy[i] += (self.term[i] - self.vy[i]) * (dt / tau).min(1.0);
                    fall = self.vy[i];
                }
                let mut hv = match kind {
                    // Heavy for its size: the wind bends its fall slowly.
                    Kind::Snow | Kind::Sand if self.lump[i] => {
                        let tau = 0.3 + 0.05 * self.size[i] / scale;
                        self.vx[i] += (air - self.vx[i]) * (dt / tau).min(1.0);
                        self.vx[i]
                    }
                    Kind::Snow => {
                        // Light: takes the air's speed almost at once, and
                        // flutters as it falls.
                        self.vx[i] += (air - self.vx[i]) * (dt / 0.12).min(1.0);
                        self.vx[i] + (self.t * 0.9 + self.phase[i]).sin() * 18.0 * scale
                    }
                    Kind::Rain => {
                        // Heavy: bends with the wind slowly, a big drop
                        // more so (its speed over gravity: 0.4 to 0.9 s).
                        self.vx[i] += (air - self.vx[i]) * (dt * GRAVITY * scale / self.vy[i]).min(1.0);
                        self.vx[i]
                    }
                    Kind::Petal | Kind::Leaf => {
                        // Fluttering: it rocks to and fro, gliding the way
                        // it tips and dropping faster when it's edge-on;
                        // some leaves tumble end over end.
                        let leaf = kind == Kind::Leaf;
                        let (om, glide, tau) = if leaf { (1.5, 62.0, 0.45) } else { (2.3, 38.0, 0.3) };
                        // (The smaller, the quicker.)
                        let usual = if leaf { 17.0 } else { 9.0 } * scale;
                        let a = self.t * om * (usual / self.size[i]).sqrt() + self.phase[i];
                        self.vx[i] += (air - self.vx[i]) * (dt / tau).min(1.0);
                        let tumble = leaf && self.phase[i] > 4.4;
                        if tumble {
                            // End over end, the smaller the quicker, and
                            // carried off to the side it turns toward: a
                            // spinning plate has lift (Andersen, Pesavento
                            // and Wang, 2005; less for round things,
                            // Tinklenberg and others, 2023).
                            let way = if self.hue[i] % 2 == 0 { 1.0 } else { -1.0 };
                            let spin = 0.7 * self.term[i] / self.size[i];
                            self.rot[i] = (self.rot[i] + spin * dt * way) % std::f32::consts::TAU;
                            if !thrown {
                                fall = self.vy[i] * (1.0 + 0.35 * (2.0 * self.rot[i]).cos());
                            }
                            // (Not while it is still flung.)
                            self.vx[i] + if thrown { 0.0 } else { way * 0.4 * self.term[i] }
                        } else {
                            if !thrown {
                                // Fast in the middle of its swing; tipped up
                                // at the turn it stops, even rises a little,
                                // and swoops back (measured there too).
                                fall = self.vy[i] * (1.0 + if leaf { 1.1 } else { 0.9 } * (2.0 * a).cos());
                            }
                            self.rot[i] = (if leaf { 0.9 } else { 0.7 }) * a.sin() + self.phase[i] * 0.2;
                            self.vx[i] + glide * scale * a.cos()
                        }
                    }
                    Kind::Sand => {
                        // Carried by the wind, with a little turbulence.
                        // (The heavier the grain, the later it follows.)
                        // (Its fall speed over gravity, as a straight line.)
                        let tau = (0.1 + (self.size[i] / scale - 1.4) * 0.2).max(0.05);
                        self.vx[i] += (air - self.vx[i]) * (dt / tau).min(1.0);
                        if !thrown {
                            fall = self.vy[i] + (self.t * 3.0 + self.phase[i] * 5.0).sin() * air.abs() * 0.1;
                        }
                        self.vx[i]
                    }
                    _ => {
                        // Loose water: thrown, then falling. (The
                        // wind bends a drip slowly, a splash's droplets,
                        // being so small, sooner.)
                        self.vy[i] = (self.vy[i] + GRAVITY * scale * dt).min(1300.0 * scale);
                        fall = self.vy[i];
                        let tau = if kind == Kind::Drip { 0.8 } else { 0.35 };
                        if air != 0.0 || kind == Kind::Drip {
                            self.vx[i] += (air - self.vx[i]) * (dt / tau).min(1.0);
                        }
                        self.life[i] -= dt;
                        self.vx[i]
                    }
                };
                if !passes && !self.lump[i] && matches!(kind, Kind::Snow | Kind::Petal | Kind::Leaf | Kind::Sand) {
                    // In front of a window's side the air piles up and slows
                    // to nothing (a stagnation zone, wider the stronger the
                    // wind) before flowing away along it: light things
                    // carried toward the side close in ever more slowly and
                    // fall on past. The stopped air turns down the face, so
                    // they speed down it and thin out, and small eddies keep
                    // stirring them back out.
                    let near = 14.0 * scale + air.abs() * 0.25;
                    for wl in &scene.walls {
                        let face = wl.face as f32;
                        let d = (px - wl.x as f32) * face;
                        if d >= 0.0 && d < near && py >= wl.y0 as f32 && py < wl.y1 as f32 {
                            let k = 1.0 - d / near;
                            if hv * face < 0.0 {
                                hv *= d / near;
                            }
                            let eddy = (0.5 + 0.5 * (self.t * 2.3 + self.phase[i] * 3.0).sin()) * (air.abs() * 0.5 + 8.0 * scale);
                            hv += face * k * eddy;
                            boost = boost.max(k * air.abs() * 0.9);
                        }
                    }
                }
                self.x[i] += hv * dt;
                self.y[i] += (fall + boost) * dt;
                // Into a window's side: nothing goes in.
                let x = self.x[i];
                let mut wall_hit = None;
                for wl in scene.walls.iter().filter(|_| !passes) {
                    let wx = wl.x as f32;
                    let crossed = if wl.face < 0 { px < wx && x >= wx } else { px >= wx && x < wx };
                    if crossed && self.y[i] >= wl.y0 as f32 && self.y[i] < wl.y1 as f32 {
                        wall_hit = Some(*wl);
                        break;
                    }
                }
                if let Some(wl) = wall_hit {
                    let face = wl.face as f32;
                    self.touches += 1;
                    match kind {
                        Kind::Rain | Kind::Spray | Kind::Drip => {
                            // Water against a side wets it: some runs down.
                            if kind == Kind::Rain && self.rng.next() < 0.3 {
                                down.push((wl.owner, face, wl.x as f32, self.y[i]));
                            }
                            self.kill(i);
                            continue;
                        }
                        _ => {
                            // Soft things don't bounce: they stop at the
                            // surface (each at its own small gap, so they
                            // don't line up), and snow sticks a moment now
                            // and then.
                            let off = self.size[i] * 0.45 + self.rng.range(0.3, 3.0) * scale;
                            self.x[i] = wl.x as f32 + face * off;
                            self.vx[i] = 0.0;
                            if kind == Kind::Snow && self.rng.next() < STICK {
                                self.hug_x[i] = self.x[i];
                                self.hug_end[i] = wl.y1 as f32;
                                self.hug_out[i] = face;
                                self.hug_owner[i] = wl.owner;
                                self.hug_off[i] = off;
                                self.hug_left[i] = self.rng.range(0.4, 1.6);
                            }
                        }
                    }
                }
            }
            let (x, y) = (self.x[i], self.y[i]);
            // Landed: on the first surface crossed this step (falling).
            let mut hit: Option<(isize, f32)> = None;
            if y > py && !passes {
                for l in scene.near(x) {
                    if x < l.x0 as f32 || x >= l.x1 as f32 || self.z[i] < l.depth || self.lump[i] && l.owner == self.hug_owner[i] {
                        continue;
                    }
                    // (Nowhere near it: nothing lies that deep, nor does a
                    // corner curve down so far.)
                    if y < l.y as f32 - 130.0 * scale || py > l.y as f32 + 40.0 * scale {
                        continue;
                    }
                    let top = l.y as f32 - self.piles.get(&l.owner).map(|p| p.height(x)).unwrap_or(0.0);
                    if py <= top && y >= top && hit.is_none_or(|(_, t)| top < t) {
                        hit = Some((l.owner, top));
                    }
                }
            }
            let gone = if let Some((owner, top)) = hit {
                match kind {
                    Kind::Snow => {
                        if self.opt.build_up {
                            landed.push((owner, x, false, self.size[i]));
                        }
                        true
                    }
                    Kind::Sand => {
                        // In a strong wind it hops on (saltation); else it
                        // settles.
                        let soggy = self.piles.get(&owner).is_some_and(|p| p.wet > 0.01 || p.col(x).is_some_and(|c| p.soggy(c) > 0.3));
                        if !soggy && self.air(y).abs() > 150.0 * scale && self.rng.next() < 0.6 {
                            self.y[i] = top - 1.0;
                            self.vy[i] = -self.rng.range(90.0, 210.0) * scale;
                            self.life[i] = 0.5;
                            false
                        } else {
                            if self.opt.build_up {
                                landed.push((owner, x, true, self.size[i]));
                            }
                            true
                        }
                    }
                    Kind::Petal | Kind::Leaf => {
                        if self.opt.build_up {
                            lie.push((i, owner, x));
                            false
                        } else {
                            true
                        }
                    }
                    Kind::Rain => {
                        // (Its energy: as its size cubed times its speed squared.)
                        let (d, v) = (self.size[i] / scale, self.vy[i] / (1500.0 * scale));
                        hits.push((Some(owner), x, top, self.vx[i], d * d * d * v * v));
                        true
                    }
                    // A drip lands with a small splash; spray just joins
                    // the water there.
                    Kind::Drip => {
                        hits.push((Some(owner), x, top, self.vx[i], if self.size[i] > 2.5 * scale { 1.0 } else { 0.0 }));
                        true
                    }
                    _ => {
                        hits.push((Some(owner), x, top, 0.0, 0.0));
                        true
                    }
                }
            } else {
                y > self.h + 30.0 || x < -100.0 || x > self.w + 100.0 || (kind == Kind::Spray && self.life[i] <= 0.0) || y < -400.0
            };
            if gone {
                self.kill(i);
            }
        }
        self.landings += (landed.len() + hits.len() + lie.len()) as u64;
        for (owner, x, sand, size) in landed {
            // As much as it weighs, spread over as wide as it is.
            let worth = if sand { 1.0 } else { (size / (FLAKE * scale)).powi(2) };
            for _ in 0..(worth + self.rng.next()) as usize {
                let x = if sand { x } else { x + self.rng.range(-0.35, 0.35) * size };
                self.settle(owner, x, sand);
            }
        }
        for (i, owner, x) in lie {
            self.lie_down(i, owner, x);
            // (Didn't find room: it slips off and falls on.)
            if !self.rest[i] && self.roll[i].is_nan() {
                self.y[i] += 2.0;
            }
            if self.rest[i] {
                self.lies(i);
            }
        }
        for (owner, x, y, vx, hard) in hits {
            self.splash(owner, x, y, vx, hard);
        }
        for (owner, face, wx, y) in down {
            self.run_down(scene, owner, face, wx, y);
        }
    }

    /// Anything moving or changing (nothing: the picture can rest).
    pub fn busy(&self) -> bool {
        self.steady > 0
            || self.alive.iter().zip(&self.rest).any(|(a, r)| *a && !*r)
            || self.piles.values().any(|p| p.wet > 0.01 || p.soaked > 0.01 || p.active > 0.0 || p.spill[0] + p.spill[1] > 1.0 || p.sides.iter().any(|s| *s > 0.5))
    }

    /// No effect is on.
    pub fn nothing(&self) -> bool {
        self.steady == 0
    }

    /// Nothing that can be seen moves (windows cover what falls), and the
    /// pointer isn't by an edge: a few looks a second are enough. What falls
    /// unseen still lands and builds up.
    pub fn calm(&self) -> bool {
        let near = 90.0 * self.scale;
        !self.seen_moving
            && !self.piles.values().any(|p| {
                p.active > 0.0
                    || p.slide.iter().any(|s| s.0 > 0.0)
                    || self.pointer.is_some_and(|m| (m.y - p.y as f32).abs() < near && m.x > p.span.0 - near && m.x < p.span.1 + near)
            })
    }

    /// Settled things per pile, for the spike report.
    pub fn report(&self) -> String {
        let mut out = String::new();
        for (o, p) in &self.piles {
            let n = p.h.iter().filter(|h| **h >= 1.0).count();
            let t: f32 = p.h.iter().sum();
            let s: f32 = p.sd.iter().sum();
            out += &format!(
                "  pile {o:#x} at ({}, {}) cols {} with snow {n} total {t:.0} sand {s:.0} water {:.0}\n",
                p.x0,
                p.y,
                p.h.len(),
                p.wet
            );
        }
        let resting = self.rest.iter().zip(&self.alive).filter(|(r, a)| **r && **a).count();
        out += &format!("  resting petals/leaves {resting}\n");
        out
    }

    /// What to draw now.
    pub fn sprites(&mut self, scene: &Scene) -> &[Sprite] {
        let scale = self.scale;
        self.sprites.clear();
        self.seen_moving = false;
        for i in 0..self.x.len() {
            if !self.alive[i] {
                continue;
            }
            let (x, y, s) = (self.x[i], self.y[i], self.size[i]);
            // (Off the screen; a streak reaches back up from its drop.)
            let tail = if self.kind[i] == Kind::Rain { 60.0 * scale } else { s };
            if y + s < 0.0 || y - tail > self.h || x + tail < 0.0 || x - tail > self.w {
                continue;
            }
            // Around windows: only over the desktop (things on a window's
            // edge or side still show). Fewer tiles change, so DWM
            // recomposes less of the screen: that is most of the cost.
            let on_edge = self.rest[i] || !self.hug_x[i].is_nan() || !self.roll[i].is_nan() || matches!(self.kind[i], Kind::Ring | Kind::Runner) || (self.lump[i] || matches!(self.kind[i], Kind::Petal | Kind::Leaf)) && self.by_corner(i);
            // Never across Nookly's own windows, the bars and menus.
            if !on_edge && {
                // (Just off the screen counts as the screen's edge there.)
                let (x, y) = (x.clamp(0.0, self.w - 1.0), y.clamp(0.0, self.h - 1.0));
                if self.opt.around { scene.over_window(x, y) } else { scene.over_clear(x, y) }
            } {
                continue;
            }
            // (Whole pixels where it can: a still picture stays the same,
            // so its tiles aren't redrawn.)
            let (x, y) = (x.round(), y.round());
            let sprite = match self.kind[i] {
                Kind::Snow => {
                    let h = s * 0.5;
                    Sprite::new(
                        D2D_RECT_F {
                            left: x - h,
                            top: y - h,
                            right: x + h,
                            bottom: y + h,
                        },
                        Cell::Flake,
                        1.0,
                    )
                }
                Kind::Sand => {
                    let h = s * 0.5;
                    Sprite {
                        rect: D2D_RECT_F {
                            left: x - h,
                            top: y - h,
                            right: x + h,
                            bottom: y + h,
                        },
                        cell: Cell::Flake,
                        alpha: 0.95,
                        rgb: if self.hue[i] == 1 { WET_SAND } else { SAND },
                        rot: 0.0,
                    }
                }
                Kind::Petal | Kind::Leaf => {
                    let leaf = self.kind[i] == Kind::Leaf;
                    // Fading out at the end of its rest.
                    let alpha = if self.rest[i] {
                        (self.life[i] / FADE).clamp(0.0, 1.0) * 0.95
                    } else {
                        0.95
                    };
                    let (hw, hh) = if leaf { (s * 0.32, s * 0.5) } else { (s * 0.36, s * 0.5) };
                    // Lying, it's seen from its side; in the air it turns
                    // over as it rocks.
                    let hw = if self.rest[i] || !self.roll[i].is_nan() {
                        hw * 0.55
                    } else {
                        hw * (0.4 + 0.6 * (self.t * if leaf { 1.1 } else { 1.7 } + self.phase[i] * 2.0).cos().abs())
                    };
                    let rgb = if leaf { LEAVES[self.hue[i] as usize % LEAVES.len()] } else { PETAL };
                    // (Turns in steps of about 3 degrees while resting, so a
                    // still one isn't redrawn.)
                    let rot = if self.rest[i] {
                        (self.rot[i] * 20.0).round() / 20.0
                    } else {
                        self.rot[i]
                    };
                    Sprite {
                        rect: D2D_RECT_F {
                            left: x - hw,
                            top: y - hh,
                            right: x + hw,
                            bottom: y + hh,
                        },
                        cell: if leaf { Cell::Leaf } else { Cell::Petal },
                        alpha: (alpha * 16.0).round() / 16.0,
                        rgb,
                        rot,
                    }
                }
                Kind::Rain => {
                    // A streak as long as the drop moves in a moment (as the
                    // eye sees it), along its own path; the head is the drop.
                    let (vx, vy) = (self.vx[i], self.vy[i]);
                    let v = (vx * vx + vy * vy).sqrt().max(1.0);
                    let len = (v * 0.022).max(6.0 * scale);
                    let (cx, cy) = (x - vx / v * len * 0.5, y - vy / v * len * 0.5);
                    let hw = s * 0.75;
                    Sprite {
                        rect: D2D_RECT_F {
                            left: cx - hw,
                            top: cy - len * 0.5,
                            right: cx + hw,
                            bottom: cy + len * 0.5,
                        },
                        cell: Cell::Streak,
                        alpha: 0.7,
                        rgb: WATER,
                        rot: (-vx).atan2(vy),
                    }
                }
                Kind::Spray => {
                    let h = s * 0.5;
                    Sprite {
                        rect: D2D_RECT_F {
                            left: x - h,
                            top: y - h,
                            right: x + h,
                            bottom: y + h,
                        },
                        cell: Cell::Flake,
                        alpha: 0.85,
                        rgb: WATER,
                        rot: 0.0,
                    }
                }
                Kind::Drip | Kind::Runner => {
                    // The trail behind it, joined to the drop.
                    if self.kind[i] == Kind::Runner && self.life[i] > 2.0 {
                        let hw = (s * 0.3).max(0.75);
                        self.sprites.push(Sprite {
                            rect: D2D_RECT_F {
                                left: x - hw,
                                top: y - self.life[i].round(),
                                right: x + hw,
                                bottom: y,
                            },
                            cell: Cell::Streak,
                            alpha: 0.5,
                            rgb: WATER,
                            rot: 0.0,
                        });
                    }
                    // A drop, a little longer than wide as it moves.
                    let (hw, hh) = (s * 0.5, s * 0.8);
                    Sprite {
                        rect: D2D_RECT_F {
                            left: x - hw,
                            top: y - hh,
                            right: x + hw,
                            bottom: y + hh,
                        },
                        cell: Cell::Flake,
                        alpha: 0.9,
                        rgb: WATER,
                        rot: 0.0,
                    }
                }
                Kind::Ring => {
                    // Spreading out as it fades.
                    let k = 1.0 - (self.life[i] / 0.3).clamp(0.0, 1.0);
                    let (hw, hh) = (s * (0.3 + 0.7 * k) * 0.5, s * (0.3 + 0.7 * k) * 0.12);
                    Sprite {
                        rect: D2D_RECT_F {
                            left: x - hw,
                            top: y - hh,
                            right: x + hw,
                            bottom: y + hh,
                        },
                        cell: Cell::Ring,
                        alpha: 0.8 * (1.0 - k),
                        rgb: WATER,
                        rot: 0.0,
                    }
                }
            };
            self.sprites.push(sprite);
            self.seen_moving |= !self.rest[i];
        }
        self.strips.resize_with(scene.ledges.len(), Strip::default);
        let mut from: Vec<f32> = Vec::new();
        let mut layers: [Vec<Sprite>; 3] = Default::default();
        for (l, strip) in scene.ledges.iter().zip(&mut self.strips) {
            let Some(p) = self.piles.get(&l.owner) else { continue };
            let key = [l.owner as i64, l.x0 as i64, l.x1 as i64, l.y as i64, p.x0 as i64, p.h.len() as i64, p.round.to_bits() as i64, p.ends as i64, p.seed.to_bits() as i64];
            if strip.key != key {
                *strip = Strip { key, pieces: Vec::new() };
            }
            let (start, end) = ((l.x0 + 1) & !1, l.x1);
            let tile = TILE as i32;
            let mut at = start;
            let mut k = 0;
            while at + COL <= end {
                let to = ((at.div_euclid(tile) + 1) * tile).min(end);
                if strip.pieces.len() == k {
                    strip.pieces.push(Piece::default());
                }
                let piece = &mut strip.pieces[k];
                p.look(at, to, &mut from);
                // (Less than a twentieth of a pixel doesn't show.)
                if piece.from.len() != from.len() || piece.from.iter().zip(&from).any(|(a, b)| (a - b).abs() > 0.05) {
                    std::mem::swap(&mut piece.from, &mut from);
                    p.draw(l.y as f32, at, to, &mut layers, &mut piece.sprites);
                }
                self.sprites.extend_from_slice(&piece.sprites);
                at = to;
                k += 1;
            }
        }
        // Wet sides: a thin sheen down a window's side where water has run.
        for wl in &scene.walls {
            let Some(p) = self.piles.get(&wl.owner) else { continue };
            let wet = p.sides[if wl.face < 0 { 0 } else { 1 }];
            if wet < 0.5 {
                continue;
            }
            // (Steps of 1/16, so a slowly drying sheen isn't redrawn every
            // frame.)
            let a = ((wet / 12.0).min(1.0) * 0.35 * 16.0).round() / 16.0;
            if a <= 0.0 {
                continue;
            }
            let x = wl.x as f32 + wl.face as f32 * 0.75 * scale;
            let hw = 0.75 * scale;
            self.sprites.push(Sprite {
                rect: D2D_RECT_F {
                    left: x - hw,
                    // (From where the corner's curve ends.)
                    top: if wl.y0 == p.y { (wl.y0 as f32 + p.round - 8.0 * scale).min(wl.y1 as f32) } else { wl.y0 as f32 },
                    right: x + hw,
                    bottom: wl.y1 as f32,
                },
                cell: Cell::Sheet,
                alpha: a,
                rgb: WATER,
                rot: 0.0,
            });
        }
        &self.sprites
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledges::{Ledge, Win};
    use windows::Win32::Foundation::RECT;

    fn opt(wind: Wind) -> Options {
        Options {
            around: true,
            build_up: true,
            wind,
            pointer: false,
        }
    }
    fn snow(n: usize) -> Counts {
        Counts { snow: n, ..Default::default() }
    }
    fn one_window() -> Scene {
        let rect = RECT {
            left: 300,
            top: 400,
            right: 1300,
            bottom: 900,
        };
        let w = Win {
            owner: 1,
            rect,
            holds: true,
            clear: false,
            round: 8.0,
        };
        Scene::build(1920, 1080, &[w], &[])
    }
    fn run(w: &mut World, s: &Scene, secs: f32) {
        w.sync(s);
        for _ in 0..(secs * 30.0) as usize {
            w.step(1.0 / 30.0, s);
        }
    }

    /// What each effect costs to move and to list, a frame (microseconds):
    /// `cargo test --release --bin nookly-ambience -- --ignored --nocapture cost`
    #[test]
    #[ignore]
    fn cost_of_each() {
        let mon = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let s = crate::ledges::staged(mon, crate::ledges::Stage::Desk);
        let all = [("snow", 400, 0, 0, 0, 0), ("rain", 0, 450, 0, 0, 0), ("petals", 0, 0, 110, 0, 0), ("leaves", 0, 0, 0, 45, 0), ("sand", 0, 0, 0, 0, 700), ("all", 400, 450, 110, 45, 700)];
        for (name, snow, rain, petals, leaves, sand) in all {
            let c = Counts { snow, rain, petals, leaves, sand };
            let mut w = World::new(c, 1920.0, 1080.0, 1.0, opt(Wind::Still));
            run(&mut w, &s, 60.0);
            let (mut a, mut b, mut f, mut n) = (0.0, 0.0, 0.0, 0);
            for _ in 0..600 {
                let t = Instant::now();
                w.step(1.0 / 30.0, &s);
                a += t.elapsed().as_secs_f64();
                let t = Instant::now();
                n += w.sprites(&s).len();
                b += t.elapsed().as_secs_f64();
                let t = Instant::now();
                w.flow(1e-6);
                f += t.elapsed().as_secs_f64();
            }
            let us = |v: f64| v * 1e6 / 600.0;
            println!("{name:7} move {:6.1} (water {:5.1}) list {:6.1}, sprites {}, alive {}", us(a), us(f), us(b), n / 600, w.alive.iter().filter(|v| **v).count());
        }
    }

    /// Each kind falls as fast, on average, as it should (m/s for sand and
    /// rain; snow's sizes hardly matter).
    #[test]
    fn falls_as_measured() {
        let v = |d: f32| sand_falls(d) / METRE;
        assert!((0.8..1.2).contains(&v(1.4)) && (2.6..3.3).contains(&v(2.4)), "{} {}", v(1.4), v(2.4));
        assert!((1.1..1.25).contains(&(snow_falls(9.0) / snow_falls(3.0))));
        let none = Scene::build(1920, 1080, &[], &[]);
        for (k, kind) in KINDS.into_iter().enumerate() {
            let mut w = world(1 << k, Wind::Still);
            run(&mut w, &none, 5.0);
            // How far each comes in two seconds, against its own pace.
            let start: Vec<(f32, f32)> = (0..w.steady).map(|i| (w.y[i], w.term[i])).collect();
            for _ in 0..240 {
                w.step(1.0 / 120.0, &none);
            }
            let kept: Vec<f32> = (0..w.steady).filter(|&i| w.y[i] > start[i].0 && w.term[i] == start[i].1 && start[i].0 > 0.0).map(|i| (w.y[i] - start[i].0) / (2.0 * w.term[i])).collect();
            // (Rain is through the screen sooner than that.)
            if kind != Kind::Rain && kept.len() > 10 {
                let mean = kept.iter().sum::<f32>() / kept.len() as f32;
                assert!((0.85..1.15).contains(&mean), "{kind:?}: {mean} of its pace, {}", kept.len());
            }
        }
    }

    /// The snow that lands is as much as its flakes weigh.
    #[test]
    fn snow_adds_up() {
        let s = one_window();
        let mut w = World::new(snow(400), 1920.0, 1080.0, 1.0, opt(Wind::Still));
        w.sync(&s);
        w.melt_at = f32::MAX;
        for _ in 0..30 * 30 {
            w.step(1.0 / 30.0, &s);
        }
        let each = total(&w) / w.landings as f32 / 0.8;
        assert!((0.8..1.2).contains(&each), "{each} a flake");
    }

    #[test]
    fn wind_leaves_no_empty_side() {
        let none = Scene::build(1920, 1080, &[], &[]);
        for d in [-1.0, 1.0] {
            let mut w = World::new(snow(900), 1920.0, 1080.0, 1.0, opt(Wind::Breeze(d)));
            run(&mut w, &none, 60.0);
            // Thirds of the screen across, in its upper half and its lower.
            for (y0, y1) in [(0.0, 540.0), (540.0, 1080.0)] {
                for k in 0..3 {
                    let x0 = k as f32 * 640.0;
                    let n = (0..w.steady).filter(|&i| w.x[i] >= x0 && w.x[i] < x0 + 640.0 && w.y[i] >= y0 && w.y[i] < y1).count();
                    assert!(n > 75, "wind {d}: {n} in third {k}, y {y0}");
                }
            }
        }
    }

    #[test]
    fn settling_off_falls_past_and_lets_go() {
        let s = one_window();
        let mut w = World::new(snow(900), 1920.0, 1080.0, 1.0, opt(Wind::Still));
        run(&mut w, &s, 60.0);
        assert!(w.piles[&1].h.iter().sum::<f32>() > 50.0);
        let mut w = w.remade(snow(900), Options { build_up: false, ..opt(Wind::Still) });
        w.landings = 0;
        run(&mut w, &s, 40.0);
        assert_eq!(w.landings, 0);
        assert_eq!(w.piles[&1].h.iter().sum::<f32>(), 0.0);
        // Some are where the window is (behind it, so not drawn).
        assert!((0..w.steady).any(|i| s.over_window(w.x[i], w.y[i])));
        // (Drawn on whole pixels: up to one inside.)
        let well_in = |x: f32, y: f32| s.over_window(x - 1.0, y - 1.0) && s.over_window(x + 1.0, y + 1.0);
        assert!(!w.sprites(&s).iter().any(|p| well_in((p.rect.left + p.rect.right) / 2.0, (p.rect.top + p.rect.bottom) / 2.0)));
    }

    #[test]
    fn over_everything_falls_in_front_and_still_settles() {
        let s = one_window();
        let mut w = World::new(snow(900), 1920.0, 1080.0, 1.0, Options { around: false, ..opt(Wind::Still) });
        run(&mut w, &s, 60.0);
        assert!(w.piles[&1].h.iter().sum::<f32>() > 50.0);
        let inside = (0..w.steady).filter(|&i| s.over_window(w.x[i], w.y[i] - 200.0) && s.over_window(w.x[i], w.y[i])).count();
        assert!(inside > 20, "{inside} in front of the window");
    }

    /// The top right corner of `one_window`, as a picture.
    fn draw(w: &mut World, s: &Scene, path: String) {
        let round = s.seen[0].round;
        let (x0, y0, pw, ph) = (1000, 310, 360, 150);
        let mut px = vec![[40.0f32, 25.0, 90.0]; pw * ph];
        for (i, p) in px.iter_mut().enumerate() {
            let (x, y) = ((x0 + i % pw) as f32 + 0.5, (y0 + i / pw) as f32 + 0.5);
            let k = ((x - (1300.0 - round)).max(0.0), (400.0 + round - y).max(0.0));
            if x < 1300.0 && y >= 400.0 && k.0 * k.0 + k.1 * k.1 <= round * round {
                *p = [0.0; 3];
            }
        }
        for sp in w.sprites(s) {
            let mut r = sp.rect;
            // (Lying things: turned on their side.)
            if sp.rot.abs() > 0.8 && matches!(sp.cell, Cell::Petal | Cell::Leaf) {
                let (cx, cy, hw, hh) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0, (r.right - r.left) / 2.0, (r.bottom - r.top) / 2.0);
                r = D2D_RECT_F { left: cx - hh, right: cx + hh, top: cy - hw, bottom: cy + hw };
            }
            let (cx0, cx1) = ((r.left as i32 - x0 as i32).max(0), (r.right as i32 + 1 - x0 as i32).min(pw as i32));
            let (cy0, cy1) = ((r.top as i32 - y0 as i32).max(0), (r.bottom as i32 + 1 - y0 as i32).min(ph as i32));
            for (cx, cy) in (cy0..cy1).flat_map(|y| (cx0..cx1).map(move |x| (x, y))) {
                let (x, y) = ((x0 as i32 + cx) as f32 + 0.5, (y0 as i32 + cy) as f32 + 0.5);
                if x < r.left || x >= r.right || y < r.top || y >= r.bottom {
                    continue;
                }
                let (u, v) = ((x - r.left) / (r.right - r.left), (y - r.top) / (r.bottom - r.top));
                let a = match sp.cell {
                    Cell::Drift => (v * 8.0).min(1.0) * 0.94,
                    Cell::Solid => 0.94,
                    Cell::Film => if y - r.top < 1.0 { 0.85 } else { 0.3 },
                    Cell::Streak => 0.6 * v,
                    Cell::Sheet => 0.8,
                    _ => ((1.0 - ((u * 2.0 - 1.0).powi(2) + (v * 2.0 - 1.0).powi(2)).sqrt()).max(0.0) * 1.6).min(1.0).powi(2),
                };
                let a = a * sp.alpha;
                px[cy as usize * pw + cx as usize].iter_mut().zip(sp.rgb).for_each(|(c, to)| *c += (255.0 * to - *c) * a);
            }
        }
        let mut out = format!("P6 {pw} {ph} 255\n").into_bytes();
        out.extend(px.iter().flatten().map(|c| *c as u8));
        std::fs::write(path, out).unwrap();
    }

    fn total(w: &World) -> f32 {
        w.piles[&1].h.iter().sum()
    }

    /// The window full of snow, its corners as Settings' are.
    fn full() -> (Scene, World) {
        let mut s = one_window();
        s.seen[0].round = 22.0;
        let mut w = World::new(snow(800), 1920.0, 1080.0, 1.0, Options { pointer: true, ..opt(Wind::Still) });
        run(&mut w, &s, 500.0);
        (s, w)
    }

    /// Move the pointer along the edge to x, at `speed` px/s.
    fn sweep(w: &mut World, s: &Scene, from: f32, to: f32, speed: f32, down: bool, mut each: impl FnMut(&mut World)) {
        let dt = 1.0 / 60.0;
        let n = ((to - from).abs() / (speed * dt)) as usize;
        let vx = speed * (to - from).signum();
        for i in 0..=n {
            w.pointer = Some(Pointer { x: from + vx * dt * i as f32, y: 396.0, vx, vy: 0.0, down, pressed: false });
            w.step(dt, s);
            each(w);
        }
    }

    const KINDS: [Kind; 5] = [Kind::Snow, Kind::Rain, Kind::Petal, Kind::Leaf, Kind::Sand];
    /// Heavy, of the kinds whose bits are set.
    fn some(bits: usize) -> Counts {
        let n = |k: usize, n: usize| if bits >> k & 1 == 1 { n } else { 0 };
        Counts { snow: n(0, 800), rain: n(1, 420), petals: n(2, 160), leaves: n(3, 80), sand: n(4, 800) }
    }
    fn world(bits: usize, wind: Wind) -> World {
        World::new(some(bits), 1920.0, 1080.0, 1.0, Options { pointer: true, ..opt(wind) })
    }

    #[test]
    fn every_mix_in_every_wind() {
        let mut s = one_window();
        s.seen[0].round = 22.0;
        std::thread::scope(|t| {
            for part in 0..6 {
                let s = &s;
                t.spawn(move || {
                    for bits in (1..32).filter(|b| b % 6 == part) {
                        for wind in [Wind::Still, Wind::Breeze(1.0), Wind::Breeze(-1.0), Wind::Storm] {
                            let mut w = world(bits, wind);
                            run(&mut w, s, 40.0);
                            sweep(&mut w, s, 500.0, 1310.0, 700.0, false, |_| {});
                            w.pointer = None;
                            run(&mut w, s, 8.0);
                            let what = format!("mix {bits:05b} {wind:?}");
                            let p = &w.piles[&1];
                            for c in 0..p.h.len() {
                                for v in [p.h[c], p.sd[c], p.w[c], p.grit[c], p.damp[c]] {
                                    assert!((-0.01..90.0).contains(&v), "{what}: {v} at {c}");
                                }
                            }
                            for i in (0..w.x.len()).filter(|&i| w.alive[i]) {
                                assert!(w.x[i].is_finite() && w.y[i].is_finite() && w.size[i] > 0.0, "{what}");
                                // Nothing seen inside the window, but what lies on its edge.
                                if w.rest[i] || !w.roll[i].is_nan() {
                                    assert!(w.y[i] < 425.0 && w.x[i] > 290.0 && w.x[i] < 1310.0, "{what}: {:?} at {}, {}", w.kind[i], w.x[i], w.y[i]);
                                }
                            }
                            // Every kind chosen is there, and no other.
                            for (k, kind) in KINDS.into_iter().enumerate() {
                                let n = (0..w.steady).filter(|&i| w.kind[i] == kind && w.y[i] > 0.0 && !w.rest[i]).count();
                                assert_eq!(n > 5, bits >> k & 1 == 1, "{what}: {n} {kind:?} falling");
                            }
                        }
                    }
                });
            }
        });
    }

    #[test]
    fn water_runs_round_the_corner_and_down_the_side() {
        let mut s = one_window();
        s.seen[0].round = 22.0;
        let mut w = world(0b10, Wind::Still);
        run(&mut w, &s, 20.0);
        let (mut round_it, mut beside, mut bottom) = (0, 0, 0);
        for _ in 0..30 * 30 {
            w.step(1.0 / 30.0, &s);
            for i in (w.steady..w.x.len()).filter(|&i| w.alive[i]) {
                let gap = (300.0 - w.x[i]).max(w.x[i] - 1300.0);
                if w.kind[i] == Kind::Runner && w.roll[i].is_nan() {
                    assert!((0.0..2.5).contains(&gap), "off the side: {gap}");
                    assert!(w.y[i] > 420.0, "beside the corner's curve: {}", w.y[i]);
                    beside += 1;
                } else if w.kind[i] == Kind::Runner {
                    round_it += 1;
                } else if w.kind[i] == Kind::Drip && w.y[i] < 900.0 {
                    panic!("a drip beside the window at {}, {}", w.x[i], w.y[i]);
                } else if w.kind[i] == Kind::Drip {
                    bottom += 1;
                }
            }
        }
        println!("round {round_it}, beside {beside}, dripping {bottom}");
        assert!(round_it > 20 && beside > 200 && bottom > 5);
        // Never the thick slab it was.
        assert!((0..w.piles[&1].w.len()).all(|c| w.piles[&1].film(c) <= 3.5));
    }

    #[test]
    fn wind_moves_each_its_own_way() {
        let s = one_window();
        // Sand: straight down in still air, nearly level in a storm.
        let slope = |wind| {
            let mut w = world(0b10000, wind);
            run(&mut w, &s, 5.0);
            let n = w.steady as f32;
            let vx = (0..w.steady).map(|i| w.vx[i].abs()).sum::<f32>() / n;
            (vx, (0..w.steady).map(|i| w.term[i]).sum::<f32>() / n)
        };
        let (still, breeze, storm) = (slope(Wind::Still), slope(Wind::Breeze(1.0)), slope(Wind::Storm));
        println!("sand {still:?} {breeze:?} {storm:?}");
        assert!(still.0 < 5.0 && still.1 > 250.0 && breeze.1 < still.1 * 0.6 && storm.0 > storm.1 * 4.0);
        // Petals and leaves: they stay in still air; wind slides them along.
        for (bits, wind) in [(0b100, Wind::Breeze(1.0)), (0b1000, Wind::Breeze(1.0))] {
            let mean = |wind| {
                let mut w = world(bits, wind);
                run(&mut w, &s, 60.0);
                let at: Vec<f32> = (0..w.x.len()).filter(|&i| w.alive[i] && w.rest[i]).map(|i| w.hug_off[i]).collect();
                assert!(!at.is_empty());
                let i = (0..w.x.len()).find(|&i| w.alive[i] && w.rest[i] && w.hug_off[i] < 700.0 && w.life[i] > 6.0).unwrap();
                let x = w.x[i];
                run(&mut w, &s, 5.0);
                w.x[i] - x
            };
            assert_eq!(mean(Wind::Still), 0.0);
            assert!(mean(wind) > 2.0, "slid {}", mean(wind));
        }
        // A storm strips settled sand off the edge; wet sand holds.
        let left = |rain: bool| {
            let mut w = world(0b10000, Wind::Still);
            run(&mut w, &s, 60.0);
            let before: f32 = w.piles[&1].sd.iter().sum();
            if rain {
                let p = w.piles.get_mut(&1).unwrap();
                p.w.iter_mut().for_each(|v| *v = 4.0);
                p.wet = 100.0;
            }
            let mut w = w.remade(some(0), opt(Wind::Storm));
            run(&mut w, &s, 30.0);
            w.piles[&1].sd.iter().sum::<f32>() / before
        };
        let (dry, wet) = (left(false), left(true));
        println!("left in a storm: dry {dry}, wet {wet}");
        assert!(dry < 0.85 && wet > dry + 0.1);
    }

    #[test]
    fn mixes_act_on_each_other() {
        let s = one_window();
        let sum = |v: &Vec<f32>| v.iter().sum::<f32>();
        // Sand on snow lies in it, and is left when the snow has melted.
        let mut w = world(0b10001, Wind::Still);
        run(&mut w, &s, 60.0);
        let p = &w.piles[&1];
        let grit = sum(&p.grit);
        assert!(grit > 20.0 && sum(&p.h) > grit, "{grit}");
        let before = grit + sum(&p.sd);
        let mut w = w.remade(some(0b10), opt(Wind::Still));
        run(&mut w, &s, 200.0);
        let p = &w.piles[&1];
        println!("sand before the rain {before}, after {}, snow {}", sum(&p.sd) + sum(&p.grit), sum(&p.h));
        assert!(sum(&p.h) < 60.0 && sum(&p.sd) > before * 0.3 && sum(&p.sd) < before * 1.3);
        assert!((0..p.sd.len()).filter(|&c| p.sd[c] > 1.0).all(|c| p.soggy(c) > 0.3), "wet sand");
        // Less snow lies where it also rains.
        let deep = |bits| {
            let mut w = world(bits, Wind::Still);
            run(&mut w, &s, 60.0);
            sum(&w.piles[&1].h)
        };
        assert!(deep(0b11) < deep(0b1) * 0.8);
        // Leaves lie on the snow, and what falls later covers them.
        let mut w = world(0b1001, Wind::Still);
        run(&mut w, &s, 90.0);
        let p = &w.piles[&1];
        assert!((0..w.x.len()).any(|i| w.alive[i] && w.rest[i] && w.hug_left[i] > 1.0));
        assert!((0..w.x.len()).any(|i| w.alive[i] && w.rest[i] && p.height(w.x[i]) > w.hug_left[i] + 1.0));
    }

    #[test]
    fn the_pointer_sweeps_petals_leaves_water_and_sand() {
        let s = one_window();
        for bits in [0b100, 0b1000, 0b1100] {
            let mut w = world(bits, Wind::Still);
            run(&mut w, &s, 60.0);
            let n = |w: &World| (0..w.x.len()).filter(|&i| w.alive[i] && w.rest[i] && (250.0..700.0).contains(&w.hug_off[i])).count();
            let (before, mut rolled) = (n(&w), 0);
            sweep(&mut w, &s, 540.0, 1310.0, 500.0, false, |w| rolled = rolled.max((0..w.x.len()).filter(|&i| w.alive[i]).filter(|&i| !w.roll[i].is_nan() || (1280.0..1330.0).contains(&w.x[i]) && (398.0..460.0).contains(&w.y[i])).count()));
            println!("mix {bits:b}: {before} lying, {} after, {rolled} over the corner at once", n(&w));
            assert!(before > 3 && n(&w) <= before / 3 && rolled > 0);
        }
        let mut w = world(0b10, Wind::Still);
        run(&mut w, &s, 30.0);
        sweep(&mut w, &s, 500.0, 1000.0, 500.0, false, |_| {});
        let p = &w.piles[&1];
        let mean = |a: usize, b: usize| p.w[a..b].iter().sum::<f32>() / (b - a) as f32;
        assert!(mean(352, 362) > 1.5 * mean(300, 345), "{} ahead, {} behind", mean(352, 362), mean(300, 345));
        // Rain breaks on the pointer: none just under it.
        let mut w = world(0b10, Wind::Still);
        run(&mut w, &s, 5.0);
        w.pointer = Some(Pointer { x: 100.0, y: 500.0, ..Default::default() });
        for _ in 0..120 {
            w.step(1.0 / 60.0, &s);
        }
        let under: Vec<_> = (0..w.steady).filter(|&i| (99.0..111.0).contains(&w.x[i]) && (545.0..800.0).contains(&w.y[i])).map(|i| (w.x[i], w.y[i], w.vx[i], w.vy[i])).collect();
        assert!(under.is_empty(), "{under:?}");
    }

    /// Pictures of every kind and some mixes at the corner, and the time a
    /// frame of each takes.
    #[test]
    #[ignore]
    fn mix_pictures() {
        let Ok(dir) = std::env::var("AMB_PICTURES") else { return };
        let mut s = one_window();
        s.seen[0].round = 22.0;
        for (name, bits, wind) in [
            ("rain", 0b10, Wind::Still),
            ("petals", 0b100, Wind::Still),
            ("leaves", 0b1000, Wind::Still),
            ("sand", 0b10000, Wind::Still),
            ("sandwind", 0b10000, Wind::Breeze(1.0)),
            ("sandrain", 0b10010, Wind::Still),
            ("snowrain", 0b11, Wind::Still),
            ("snowsand", 0b10001, Wind::Still),
            ("petalrain", 0b110, Wind::Breeze(1.0)),
            ("snowleaves", 0b1001, Wind::Still),
            ("all", 0b11111, Wind::Still),
            ("allstorm", 0b11111, Wind::Storm),
        ] {
            let mut w = world(bits, wind);
            run(&mut w, &s, 120.0);
            let t = Instant::now();
            for _ in 0..600 {
                w.step(1.0 / 60.0, &s);
                w.sprites(&s);
            }
            println!("{name}: {:.2} ms a frame, {} sprites", t.elapsed().as_secs_f32() * 1000.0 / 600.0, w.sprites(&s).len());
            draw(&mut w, &s, format!("{dir}/mix_{name}.ppm"));
            sweep(&mut w, &s, 1000.0, 1290.0, 500.0, false, |_| {});
            draw(&mut w, &s, format!("{dir}/mix_{name}_swept.ppm"));
        }
    }

    /// Pictures of a slide at the corner and of a sweep, in the folder
    /// AMB_PICTURES names: `cargo test pictures -- --ignored`.
    #[test]
    #[ignore]
    fn pictures() {
        let Ok(dir) = std::env::var("AMB_PICTURES") else { return };
        let (s, mut w) = full();
        // Until the right end slides.
        for _ in 0..60 * 120 {
            w.step(1.0 / 60.0, &s);
            if w.piles[&1].slide[1].0 > 0.0 {
                break;
            }
        }
        for k in 0..4 {
            draw(&mut w, &s, format!("{dir}/slide{k}.ppm"));
            for _ in 0..24 {
                w.step(1.0 / 60.0, &s);
            }
        }
        let (s, mut w) = full();
        for (k, (a, b)) in [(850.0, 1080.0), (1080.0, 1170.0), (1170.0, 1260.0), (1260.0, 1306.0)].into_iter().enumerate() {
            sweep(&mut w, &s, a, b, 400.0, true, |_| {});
            draw(&mut w, &s, format!("{dir}/sweep{k}.ppm"));
        }
    }

    #[test]
    fn a_full_edge_slides_off_now_and_then() {
        let (s, mut w) = full();
        let (mut slides, mut on, mut most, mut quiet) = (0, false, 0, 0);
        for _ in 0..30 * 120 {
            w.step(1.0 / 30.0, &s);
            let p = &w.piles[&1];
            let now = p.slide[1].0 > 0.0;
            slides += (now && !on) as u32;
            on = now;
            // Beside the window's right side, just below its corner.
            let n = (0..w.x.len()).filter(|&i| w.alive[i] && w.x[i] >= 1300.0 && w.x[i] < 1330.0 && w.y[i] > 395.0 && w.y[i] < 500.0).count();
            most = most.max(n);
            quiet += (n <= 6) as u32;
        }
        println!("slides {slides}, most at once {most}, quiet {quiet} of 3600");
        assert!((2..=20).contains(&slides), "{slides} slides in two minutes");
        // They come and go: no clump that hangs there.
        assert!(most > 8 && quiet > 2300, "most {most}, quiet {quiet}");
        // Still well covered, and thinner toward the end.
        assert!(total(&w) > 3000.0, "{}", total(&w));
    }

    #[test]
    fn sweeping_heaps_it_up_and_over_the_end() {
        for down in [true, false] {
            let (s, mut w) = full();
            let before = total(&w);
            let flat = w.piles[&1].h.iter().copied().fold(0.0, f32::max);
            sweep(&mut w, &s, 700.0, 1000.0, 400.0, down, |_| {});
            let p = &w.piles[&1];
            let peak = (0..p.h.len()).max_by(|&a, &b| p.h[a].total_cmp(&p.h[b])).unwrap();
            let x = p.col_x(peak);
            assert!(p.h[peak] > flat * 2.5, "a heap: {} over {flat}", p.h[peak]);
            assert!((1000.0..1070.0).contains(&x), "a little ahead of the pointer: {x}");
            // No wall: it slopes down on both sides, also while it's pushed.
            let steepest = p.h.windows(2).map(|v| (v[0] - v[1]).abs()).fold(0.0, f32::max);
            assert!(steepest < 5.0, "steepest {steepest}");
            assert!(p.h[(990 - 300) / 2] > 5.0, "snow lies behind the pointer too");
            let left = &p.h[(750 - 300) / 2..(930 - 300) / 2];
            let mean = left.iter().sum::<f32>() / left.len() as f32;
            println!("left behind: mean {mean}, most {}", left.iter().copied().fold(0.0, f32::max));
            assert!(mean < 1.6, "swept clear behind it, but for a few bits: {mean}");
            assert!(total(&w) > before * 0.9, "none of it vanishes: {before} to {}", total(&w));
            // Let go: it stays, sloping both ways.
            w.pointer = None;
            run(&mut w, &s, 3.0);
            let p = &w.piles[&1];
            assert!(p.h.iter().copied().fold(0.0, f32::max) > flat * 1.8);
            assert!(p.h.windows(2).all(|v| (v[0] - v[1]).abs() < 2.6));
            // On over the end: it pours off there.
            let mut falling = 0;
            sweep(&mut w, &s, 960.0, 1310.0, 400.0, down, |w| {
                falling = falling.max((w.steady..w.x.len()).filter(|&i| w.alive[i] && w.x[i] > 1290.0 && w.y[i] > 400.0).count());
            });
            assert!(falling > 15, "{falling} falling");
            assert!(w.piles[&1].h[480..].iter().all(|h| *h < 12.0));
        }
    }

    /// Pushed over an end, all of it leaves from the corner itself, and
    /// flies as far as it was pushed fast.
    #[test]
    fn what_is_pushed_over_flies_off_the_corner() {
        let mut s = one_window();
        s.seen[0].round = 22.0;
        for (name, bits) in [("snow", 0b1), ("sand", 0b10000), ("wet sand", 0b10010), ("slush", 0b11), ("petals", 0b100), ("leaves", 0b1000), ("wet leaves", 0b1010)] {
            for (end, out) in [(1300.0f32, 1.0f32), (300.0, -1.0)] {
                let mut reach = Vec::new();
                for speed in [120.0, 500.0, 1500.0] {
                    let mut w = world(bits, Wind::Still);
                    if bits == 0b11 {
                        // (Snow first: heavy rain leaves none for long.)
                        w = world(0b1, Wind::Still);
                        run(&mut w, &s, 90.0);
                        w = w.remade(some(bits), Options { pointer: true, ..opt(Wind::Still) });
                        run(&mut w, &s, 5.0);
                    } else {
                        run(&mut w, &s, if bits & 0b10 == 0 { 90.0 } else { 60.0 });
                    }
                    let wet = bits & 0b10 > 0;
                    if !wet {
                        // (Nothing more falls, so only what's pushed moves.)
                        for i in 0..w.steady {
                            if !w.rest[i] {
                                w.y[i] = -100000.0;
                                w.alive[i] = false;
                            }
                        }
                    }
                    // (What slid off by itself before.)
                    for i in w.steady..w.x.len() {
                        if w.alive[i] && w.lump[i] {
                            w.kill(i);
                        }
                    }
                    let mut on = vec![false; w.x.len()];
                    let mut from_here = vec![false; w.x.len()];
                    let mut was_resting = w.rest.clone();
                    let mut far = vec![0.0f32; w.x.len()];
                    let mut look = |w: &mut World| {
                        for i in 0..w.x.len() {
                            if !w.alive[i] || w.kind[i] == Kind::Runner {
                                (on[i], from_here[i], was_resting[i]) = (false, false, false);
                                continue;
                            }
                            let d = (w.x[i] - end) * out;
                            let rolling = !w.roll[i].is_nan() && w.hug_out[i] == out;
                            // (Fast, it leaves the curve in the very step it
                            // comes to it.)
                            let lump = w.lump[i] && w.hug_out[i] == out;
                            let fresh = !on[i] && !rolling && !from_here[i] && (lump || was_resting[i] && !w.rest[i] && w.life[i] <= 0.0 && w.y[i] > 300.0);
                            was_resting[i] = w.rest[i];
                            // (Some float off the other end meanwhile.)
                            if (on[i] && !rolling || fresh) && d > -200.0 {
                                // Just left: still by the corner's curve, and seen there.
                                assert!((-22.0..32.0).contains(&d) && w.y[i] < 445.0, "{name}: left at {d}, {}", w.y[i]);
                                assert!(d > 0.0 || w.by_corner(i) || w.y[i] < 400.0, "{name}: hidden at {d}, {}", w.y[i]);
                                from_here[i] = true;
                            }
                            on[i] = rolling;
                            if from_here[i] && w.y[i] < 600.0 {
                                far[i] = far[i].max(d);
                            }
                        }
                    };
                    sweep(&mut w, &s, end - out * 300.0, end + out * 60.0, speed, false, &mut look);
                    w.pointer = None;
                    for _ in 0..150 {
                        w.step(1.0 / 60.0, &s);
                        look(&mut w);
                    }
                    // No hill is left standing at the corner.
                    let p = &w.piles[&1];
                    let n = p.h.len();
                    let hill = (0..50).map(|j| p.depth(if out < 0.0 { j } else { n - 1 - j })).fold(0.0, f32::max);
                    assert!(hill < 21.0, "{name} at {speed}: a hill of {hill}");
                    let mut far: Vec<f32> = far.into_iter().filter(|f| *f > 0.0).collect();
                    far.sort_by(f32::total_cmp);
                    assert!(far.len() > 4, "{name} at {speed}: {}", far.len());
                    reach.push((far[far.len() / 2], far[far.len() * 9 / 10]));
                }
                println!("{name}, end {end}: (half, most) reach {reach:.0?}");
                // (A leaf that comes off gently still sails off to a side,
                // end over end, on its way down.)
                let gently = if name.contains("leaves") { 185.0 } else { 130.0 };
                assert!(reach[0].0 > 6.0 && reach[0].1 < gently, "{name} {reach:?}");
                assert!(reach[2].1 > reach[0].1 * 1.3 && reach[2].1 > 60.0, "{name} {reach:?}");
            }
        }
    }

    /// Pictures of it, at three moments, slow and fast.
    #[test]
    #[ignore]
    fn fling_pictures() {
        let Ok(dir) = std::env::var("AMB_PICTURES") else { return };
        let mut s = one_window();
        s.seen[0].round = 22.0;
        for (name, bits) in [("snow", 0b1), ("sand", 0b10000), ("wetsand", 0b10010), ("leaves", 0b1100)] {
            for (how, speed) in [("slow", 150.0), ("fast", 1200.0)] {
                let mut w = world(bits, Wind::Still);
                run(&mut w, &s, 90.0);
                sweep(&mut w, &s, 1000.0, 1290.0, speed, false, |_| {});
                for k in 0..3 {
                    draw(&mut w, &s, format!("{dir}/fling_{name}_{how}{k}.ppm"));
                    w.pointer = None;
                    for _ in 0..12 {
                        w.step(1.0 / 60.0, &s);
                    }
                }
            }
        }
    }

    /// Whatever has settled, along the whole bottom (the taskbar) or on a
    /// window: as much keeps falling, second after second.
    #[test]
    fn it_never_stops_falling() {
        let bar = Ledge { owner: 9, x0: 0, x1: 1920, y: 1032, depth: 0.0 };
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        let win = |owner, rect| Win { owner, rect, holds: true, clear: false, round: 8.0 };
        let scenes = [
            ("bar", Scene::build(1920, 1080, &[], &[bar])),
            ("no bar", Scene::build(1920, 1080, &[], &[])),
            ("wide window high up", Scene::build(1920, 1080, &[win(1, r(-9, 300, 1929, 1000))], &[bar])),
        ];
        for (at, s) in &scenes {
            for (k, kind) in KINDS.into_iter().enumerate() {
                for wind in [Wind::Still, Wind::Breeze(1.0), Wind::Storm] {
                    let mut w = world(1 << k, wind);
                    run(&mut w, s, 20.0);
                    let (mut least, mut sum, mut lying) = (usize::MAX, 0, 0);
                    for _ in 0..300 {
                        run(&mut w, s, 1.0);
                        let n = (0..w.x.len()).filter(|&i| w.alive[i] && w.kind[i] == kind && !w.rest[i] && w.y[i] > -60.0).count();
                        least = least.min(n);
                        sum += n;
                        lying = lying.max((0..w.x.len()).filter(|&i| w.alive[i] && w.rest[i]).count());
                    }
                    println!("{at}, {kind:?} {wind:?}: falling {} on average, never under {least}; at most {lying} lying", sum / 300);
                    assert!(least * 2 > sum / 300 && sum / 300 > w.steady / 2, "{at}, {kind:?} {wind:?}: {least} of {}", w.steady);
                    assert!(lying <= w.steady * 2 + 10, "{at}, {kind:?}: {lying} lying");
                }
            }
        }
    }

    #[test]
    fn a_changed_setting_leaves_the_rest_falling() {
        let w = World::new(snow(200), 1920.0, 1080.0, 1.0, opt(Wind::Still));
        let (x, y) = (w.x.clone(), w.y.clone());
        let w = w.remade(snow(200), opt(Wind::Storm));
        assert!(w.opt.wind == Wind::Storm && w.x == x && w.y == y);
        let w = w.remade(Counts { rain: 100, ..snow(100) }, opt(Wind::Still));
        assert!(w.x[..100] == x[..100] && w.y[..100] == y[..100]);
        assert_eq!((w.steady, w.kind[150] == Kind::Rain), (200, true));
    }
}

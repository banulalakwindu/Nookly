//! Fitting the bar to the screen: how many app tiles show and whether the
//! rest go into an overflow tile. Pure, so it's tested without a window.

pub use nookly_core::barcfg::place;

/// What fits: `shown` app tiles, then an overflow tile if `overflow`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Fit {
    pub shown: usize,
    pub overflow: bool,
}

/// `n` apps, at most `max` of them shown (0 = as many as fit), in `room`
/// DIPs, each tile `tile` wide with `gap` between tiles. The overflow tile
/// is the same size as an app tile. With any room at all, at least one app
/// shows next to the overflow tile.
pub fn fit_apps(n: usize, max: usize, room: f32, tile: f32, gap: f32) -> Fit {
    if n == 0 {
        return Fit { shown: 0, overflow: false };
    }
    let slots = (((room + gap) / (tile + gap)).floor().max(0.0)) as usize;
    let cap = if max == 0 { usize::MAX } else { max };
    if n <= cap && n <= slots {
        return Fit { shown: n, overflow: false };
    }
    // The overflow tile takes a slot of its own.
    let shown = cap.min(slots.saturating_sub(1)).min(n).max(if slots >= 2 { 1 } else { 0 });
    // A "more" tile for a single app is pointless: the app takes its place
    // (the same width).
    if n - shown == 1 && slots > shown {
        return Fit { shown: n, overflow: false };
    }
    Fit { shown, overflow: true }
}

/// The same for several rows of apps (`ns` in each) that share `room`: the
/// longest give way first, each keeping one app and its "more" tile.
pub fn fit_rows(ns: &[usize], max: usize, room: f32, tile: f32, gap: f32) -> Vec<Fit> {
    if let [n] = ns {
        return vec![fit_apps(*n, max, room, tile, gap)];
    }
    let slots = |n: usize| if max == 0 || n <= max + 1 { n } else { max + 1 };
    let mut v: Vec<usize> = ns.iter().map(|&n| slots(n)).collect();
    let width = |k: usize| if k == 0 { 0.0 } else { k as f32 * tile + (k - 1) as f32 * gap };
    while v.iter().map(|&k| width(k)).sum::<f32>() > room + 0.5 {
        let Some(i) = (0..v.len()).filter(|&i| v[i] > 2).max_by_key(|&i| (v[i], std::cmp::Reverse(i))) else { break };
        v[i] -= 1;
    }
    ns.iter().zip(&v).map(|(&n, &k)| fit_apps(n, max, width(k), tile, gap)).collect()
}

/// Where an app lands when it's dropped, as "before the one at this place
/// in the list" (`apps::Apps::move_to`). The bar shows the first `shown`
/// apps and the rest are in the "more apps" grid, so one that comes out
/// pushes the bar's last app in, and one that goes in lets the grid's first
/// out. `k`: before this place; `on_bar`: dropped among the bar's tiles
/// (else among the grid's).
pub fn landing(from: usize, k: usize, on_bar: bool, shown: usize) -> usize {
    if on_bar {
        // From the grid, past the bar's last tile: it becomes the last.
        if from >= shown { k.min(shown.saturating_sub(1)) } else { k.min(shown) }
    } else if from < shown {
        // From the bar: into the grid, not just to the bar's end.
        k.max(shown + 1)
    } else {
        k.max(shown)
    }
}

/// Width of the app section for a fit.
pub fn apps_width(f: Fit, tile: f32, gap: f32) -> f32 {
    let k = f.shown + f.overflow as usize;
    if k == 0 { 0.0 } else { k as f32 * tile + (k - 1) as f32 * gap }
}

/// How wide each section shows: what it wants if that fits in `room`; else
/// the one with the apps (`first`) gives way first, down to its `floor`,
/// then the widest of the others, and with no room for all the floors they
/// all shrink alike. Never wider together than `room`.
pub fn share(want: &[f32], floor: &[f32], first: Option<usize>, room: f32) -> Vec<f32> {
    let mut v = want.to_vec();
    let over = |v: &[f32]| v.iter().sum::<f32>() - room.max(0.0);
    if over(&v) <= 0.0 {
        return v;
    }
    if let Some(f) = first {
        v[f] = (v[f] - over(&v)).max(floor[f].min(want[f]));
    }
    if over(&v) > 0.01 {
        // The widest come down to one width.
        let cut = |l: f32| -> Vec<f32> { (0..v.len()).map(|i| if Some(i) == first { v[i] } else { v[i].min(l.max(floor[i])) }).collect() };
        let (mut lo, mut hi) = (0.0, v.iter().copied().fold(0.0, f32::max));
        for _ in 0..24 {
            let mid = (lo + hi) / 2.0;
            if over(&cut(mid)) > 0.0 { hi = mid } else { lo = mid }
        }
        v = cut(lo);
    }
    let sum: f32 = v.iter().sum();
    if sum > room + 0.01 {
        v.iter_mut().for_each(|w| *w *= room.max(0.0) / sum);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use nookly_core::barcfg::Align;

    #[test]
    fn sections_share_the_room() {
        let want = [90.0, 700.0, 300.0, 200.0];
        let floor = [80.0, 248.0, 80.0, 80.0];
        assert_eq!(share(&want, &floor, Some(1), 1300.0), want);
        // The apps first, then the widest of the rest, then all alike.
        assert_eq!(share(&want, &floor, Some(1), 1000.0), [90.0, 410.0, 300.0, 200.0]);
        let v = share(&want, &floor, Some(1), 738.0);
        assert!((v[1] - 248.0).abs() < 0.01 && (v[2] - 200.0).abs() < 0.1 && v[0] == 90.0 && (v[3] - 200.0).abs() < 0.1, "{v:?}");
        for room in (0..1400).step_by(37) {
            for first in [None, Some(1)] {
                let v = share(&want, &floor, first, room as f32);
                assert!(v.iter().sum::<f32>() <= room as f32 + 0.05, "{room} {v:?}");
                assert!(v.iter().zip(want).all(|(a, b)| *a <= b + 0.01 && *a >= 0.0));
            }
        }
        assert!(share(&[], &[], None, 100.0).is_empty());
    }

    #[test]
    fn sections_line_up() {
        let w = [100.0, 200.0, 100.0];
        assert_eq!(place(Align::Left, &w, 10.0, 1000.0, Some(0.0)), [0.0, 110.0, 320.0]);
        assert_eq!(place(Align::Center, &w, 10.0, 1000.0, Some(0.0)), [290.0, 400.0, 610.0]);
        assert_eq!(place(Align::Right, &w, 10.0, 1000.0, Some(0.0)), [580.0, 690.0, 900.0]);
        assert_eq!(place(Align::Spread, &w, 10.0, 1000.0, Some(0.0)), [0.0, 400.0, 900.0]);
        assert_eq!(place(Align::End, &w, 10.0, 1000.0, Some(0.0)), [345.0, 455.0, 900.0]);
        // Its right end isn't on this screen: the rest stays in the middle.
        assert_eq!(place(Align::End, &w, 10.0, 1000.0, None), place(Align::Center, &w, 10.0, 1000.0, None));
        // One alone, none, and no room to spare: never on top of each other.
        for a in Align::ALL {
            assert!(place(a, &[], 10.0, 100.0, Some(0.0)).is_empty());
            assert!((0.0..=60.0).contains(&place(a, &[40.0], 10.0, 100.0, Some(0.0))[0]));
            for span in [300.0, 420.0, 430.0, 500.0, 700.0] {
                let v = place(a, &w, 10.0, span, Some(0.0));
                assert!((1..3).all(|i| v[i] >= v[i - 1] + w[i - 1] + 9.99) && v[0] >= 0.0, "{a:?} {span} {v:?}");
                assert!(span < 420.0 || v[2] + w[2] <= span + 0.01, "{a:?} {span} {v:?}");
            }
        }
    }

    const TILE: f32 = 40.0;
    const GAP: f32 = 2.0;

    #[test]
    fn everything_fits() {
        assert_eq!(fit_apps(5, 0, 1000.0, TILE, GAP), Fit { shown: 5, overflow: false });
        assert_eq!(fit_apps(0, 0, 1000.0, TILE, GAP), Fit { shown: 0, overflow: false });
    }

    #[test]
    fn rows_of_apps_share_the_room() {
        let w = |v: &[Fit]| v.iter().map(|f| apps_width(*f, TILE, GAP)).sum::<f32>();
        // One row: as ever.
        for n in 0..30 {
            assert_eq!(fit_rows(&[n], 4, 300.0, TILE, GAP), [fit_apps(n, 4, 300.0, TILE, GAP)]);
        }
        assert_eq!(fit_rows(&[3, 1, 5], 0, 1000.0, TILE, GAP).iter().map(|f| f.shown).collect::<Vec<_>>(), [3, 1, 5]);
        // The longest first, and never none of them.
        let v = fit_rows(&[3, 1, 9], 0, 380.0, TILE, GAP);
        assert_eq!((v[0].shown, v[1].shown, v[2]), (3, 1, Fit { shown: 4, overflow: true }));
        for room in [0.0, 90.0, 200.0, 333.0, 500.0, 900.0] {
            let v = fit_rows(&[7, 1, 2, 12], 0, room, TILE, GAP);
            assert!(v.iter().all(|f| f.shown > 0), "{room} {v:?}");
            assert!(w(&v) <= room.max(290.0), "{room} {v:?}");
        }
        assert_eq!(fit_rows(&[9, 2], 3, 1e6, TILE, GAP), [Fit { shown: 3, overflow: true }, Fit { shown: 2, overflow: false }]);
    }

    #[test]
    fn dropping_between_bar_and_grid() {
        // What the list looks like after a move (as Apps::move_to does it).
        let mv = |from: usize, k: usize, on_bar: bool| {
            let to = landing(from, k, on_bar, 3);
            let mut v: Vec<char> = "abcde".chars().collect();
            if to != from && to != from + 1 {
                let c = v.remove(from);
                v.insert(if to > from { to - 1 } else { to }.min(v.len()), c);
            }
            v.into_iter().collect::<String>()
        };
        // The bar shows abc; the grid has de.
        assert_eq!(mv(4, 0, true), "eabcd"); // out, first: c went into the grid
        assert_eq!(mv(3, 3, true), "abdce"); // out, past the bar's last tile
        assert_eq!(mv(0, 3, true), "bcade"); // along the bar, to its end
        assert_eq!(mv(0, 3, false), "bcdae"); // into the grid: d came out
        assert_eq!(mv(0, 5, false), "bcdea"); // into the grid, last
        assert_eq!(mv(4, 3, false), "abced"); // within the grid
    }

    #[test]
    fn max_apps_limits_and_overflows() {
        assert_eq!(fit_apps(12, 8, 2000.0, TILE, GAP), Fit { shown: 8, overflow: true });
        assert_eq!(fit_apps(8, 8, 2000.0, TILE, GAP), Fit { shown: 8, overflow: false });
        // One app more than the limit: it shows instead of a "more" tile.
        assert_eq!(fit_apps(9, 8, 2000.0, TILE, GAP), Fit { shown: 9, overflow: false });
        assert_eq!(fit_apps(4, 3, 2000.0, TILE, GAP), Fit { shown: 4, overflow: false });
        assert_eq!(fit_apps(5, 3, 2000.0, TILE, GAP), Fit { shown: 3, overflow: true });
    }

    #[test]
    fn screen_width_limits() {
        // 1280 px at 150%: 853 DIPs, about 500 left for apps -> 11 slots.
        let f = fit_apps(40, 0, 500.0, TILE, GAP);
        assert_eq!(f, Fit { shown: 10, overflow: true });
        assert!(apps_width(f, TILE, GAP) <= 500.0);
        // 4K at 100%: plenty of room.
        assert_eq!(fit_apps(40, 0, 3000.0, TILE, GAP), Fit { shown: 40, overflow: false });
    }

    #[test]
    fn tiny_room_keeps_one_app_and_overflow() {
        let f = fit_apps(10, 0, 82.0, TILE, GAP);
        assert_eq!(f, Fit { shown: 1, overflow: true });
        assert!(apps_width(f, TILE, GAP) <= 82.0);
        // No room for two tiles: only the overflow tile.
        assert_eq!(fit_apps(10, 0, 50.0, TILE, GAP), Fit { shown: 0, overflow: true });
    }

    #[test]
    fn never_wider_than_room() {
        for n in 0..50 {
            for max in [0, 1, 3, 8, 20] {
                for room in [40.0, 90.0, 300.0, 777.0, 1500.0] {
                    let f = fit_apps(n, max, room, TILE, GAP);
                    assert!(apps_width(f, TILE, GAP) <= room.max(TILE), "n={n} max={max} room={room} {f:?}");
                    assert!(f.shown <= n);
                    if max > 0 {
                        // (One more when it takes the "more" tile's place.)
                        assert!(f.shown <= max || (f.shown == max + 1 && !f.overflow));
                    }
                    if f.overflow {
                        assert!(n - f.shown >= 2, "a more tile holds two or more");
                    }
                }
            }
        }
    }
}

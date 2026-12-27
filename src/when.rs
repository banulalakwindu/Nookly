//! When to wake next. Nothing in Nookly runs "every second, to be sure":
//! each part says at what time it next has something to do, and the program
//! sleeps until the earliest (or until Windows says that something changed).
//!
//! Times are the PC's clock (seconds since 1970), the sleep itself is a
//! length of time. When the clock is set, or the PC wakes from sleep, that
//! length is wrong: Windows says so (WM_TIMECHANGE, WM_POWERBROADCAST) and
//! it's worked out again. No sleep is ever longer than to the next minute,
//! so even without being told nothing is later than that.

/// Nothing to do until something happens.
pub const NEVER: f64 = f64::INFINITY;

/// Just after the clock's next minute (every time zone is whole minutes
/// away from the others).
pub fn next_minute(now: f64) -> f64 {
    (now / 60.0).floor() * 60.0 + 60.0 + 0.02
}

/// Just after the clock's next second.
pub fn next_second(now: f64) -> f64 {
    now.floor() + 1.0 + 0.02
}

/// How long to sleep (ms) until the earliest of these times. One that has
/// passed: at once, nearly.
pub fn sleep_ms(now: f64, due: impl IntoIterator<Item = f64>) -> u32 {
    let first = due.into_iter().filter(|d| !d.is_nan()).fold(next_minute(now), f64::min);
    // (Rounded up: a little late, never too early for nothing.)
    ((first - now) * 1000.0).ceil().clamp(10.0, 60_100.0) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-27 00:00:00 UTC.
    const T: f64 = 1_798_329_600.0;

    /// A clock, and something that must happen at `due`.
    struct Pc {
        now: f64,
        due: f64,
        /// When the timer goes off, in time awake.
        timer: f64,
        awake: f64,
        wakes: u32,
        done: Option<f64>,
        minutes: Vec<i64>,
    }

    impl Pc {
        fn new(now: f64, due: f64) -> Pc {
            let mut p = Pc { now, due, timer: 0.0, awake: 0.0, wakes: 0, done: None, minutes: vec![(now / 60.0).floor() as i64] };
            p.look();
            p
        }
        /// What the program does when it wakes.
        fn look(&mut self) {
            if self.done.is_none() && self.now >= self.due {
                self.done = Some(self.now);
            }
            let m = (self.now / 60.0).floor() as i64;
            if self.minutes.last() != Some(&m) {
                self.minutes.push(m);
            }
            let due = if self.done.is_some() { NEVER } else { self.due };
            self.timer = self.awake + sleep_ms(self.now, [due, NEVER]) as f64 / 1000.0;
        }
        fn run(&mut self, secs: f64) {
            let end = self.awake + secs;
            while self.timer <= end {
                self.now += self.timer - self.awake;
                self.awake = self.timer;
                self.wakes += 1;
                self.look();
            }
            self.now += end - self.awake;
            self.awake = end;
        }
    }

    #[test]
    fn a_reminder_on_time_and_hardly_awake() {
        let mut p = Pc::new(T + 13.4, T + 1234.5);
        p.run(1800.0);
        let late = p.done.unwrap() - (T + 1234.5);
        assert!((0.0..0.1).contains(&late), "{late}");
        // Once a minute and once for it, not 1800 times.
        assert!(p.wakes <= 32, "{}", p.wakes);
    }

    #[test]
    fn every_minute_is_seen_once() {
        let mut p = Pc::new(T + 59.99, NEVER);
        p.run(600.0);
        let first = (T / 60.0) as i64;
        assert_eq!(p.minutes, (first..=first + 10).collect::<Vec<_>>());
        assert!(p.wakes <= 11, "{}", p.wakes);
    }

    #[test]
    fn asleep_over_it() {
        // The PC sleeps two hours, over the reminder; Windows says when it's back.
        let mut p = Pc::new(T, T + 3600.0);
        p.run(100.0);
        p.now += 7200.0;
        p.look();
        assert_eq!(p.done, Some(T + 7300.0));
        // Not told: at the next minute it counted on, at the latest.
        let mut p = Pc::new(T, T + 3600.0);
        p.run(100.0);
        p.now += 7200.0;
        p.run(60.1);
        assert!(p.done.unwrap() - (T + 7300.0) < 60.1);
    }

    #[test]
    fn the_clock_is_set() {
        // Forward, past it: right away.
        let mut p = Pc::new(T, T + 600.0);
        p.run(10.0);
        p.now += 1200.0;
        p.look();
        assert!(p.done.is_some());
        // Back an hour: it waits for its own time, by the new clock.
        let mut p = Pc::new(T, T + 600.0);
        p.run(10.0);
        p.now -= 3600.0;
        p.look();
        p.run(3600.0);
        assert!(p.done.is_none());
        p.run(600.0);
        assert!((0.0..0.1).contains(&(p.done.unwrap() - (T + 600.0))));
    }

    #[test]
    fn limits() {
        assert_eq!(sleep_ms(T, [T - 5.0]), 10);
        assert_eq!(sleep_ms(T, [f64::NAN, NEVER]), 60_020);
        assert!((1019..=1021).contains(&sleep_ms(T, [next_second(T)])));
        assert!(sleep_ms(T + 0.5, [next_second(T + 0.5)]) <= 521);
    }
}

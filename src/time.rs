//! Local wall-clock helpers (no chrono dependency).

use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTimeAsFileTime};

pub const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
pub const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
pub const MONTH_NAMES: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// Docs/demo mode (`nookly --render-docs`): fixed 16:20 clock, demo media.
pub static DEMO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn demo() -> bool {
    DEMO.load(std::sync::atomic::Ordering::Relaxed)
}

/// 12-hour clock (Settings > General); mirrors `Settings::clock12`.
pub static H12: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Show seconds on the clock face (Settings > Look); mirrors
/// `Settings::seconds`.
pub static SECONDS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn seconds() -> bool {
    SECONDS.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn h12() -> bool {
    H12.load(std::sync::atomic::Ordering::Relaxed)
}

/// Clock face: "4:20" (12-hour, like a phone's status bar) or "16:20".
pub fn clock(hour: u32, min: u32) -> String {
    if h12() {
        let h = match hour % 12 {
            0 => 12,
            h => h,
        };
        format!("{h}:{min:02}")
    } else {
        format!("{:02}:{min:02}", hour % 24)
    }
}

/// A time in a list or message: "4:20 PM" or "16:20".
pub fn clock_full(hour: u32, min: u32) -> String {
    if h12() {
        format!("{} {}", clock(hour, min), if hour % 24 < 12 { "AM" } else { "PM" })
    } else {
        clock(hour, min)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Now {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub dow: u16,
    pub hour: u16,
    pub min: u16,
    pub sec: u16,
    /// Unix time in seconds (UTC, fractional).
    pub unix: f64,
}

impl Now {
    pub fn get() -> Now {
        let mut st: SYSTEMTIME = unsafe { GetLocalTime() };
        if demo() {
            st.wHour = 16;
            st.wMinute = 20;
            st.wSecond = 0;
        }
        Now {
            year: st.wYear,
            month: st.wMonth,
            day: st.wDay,
            dow: st.wDayOfWeek,
            hour: st.wHour,
            min: st.wMinute,
            sec: st.wSecond,
            unix: unix_now(),
        }
    }
    /// "2026-10-27", used as a key for per-day data.
    pub fn day_key(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
    /// Minutes since local midnight.
    pub fn minute_of_day(&self) -> u32 {
        self.hour as u32 * 60 + self.min as u32
    }
    /// The clock face ("4:20" or "16:20").
    pub fn hhmm(&self) -> String {
        if seconds() {
            format!("{}:{:02}", clock(self.hour as u32, self.min as u32), self.sec)
        } else {
            clock(self.hour as u32, self.min as u32)
        }
    }
    /// "4:20 PM" or "16:20".
    pub fn hhmm_full(&self) -> String {
        clock_full(self.hour as u32, self.min as u32)
    }
    /// "Tue 27 Oct"
    pub fn short_date(&self) -> String {
        format!(
            "{} {} {}",
            DAYS[self.dow as usize % 7],
            self.day,
            MONTHS[(self.month as usize).saturating_sub(1) % 12]
        )
    }
}

/// Unix seconds from the system clock.
/// Days in a month (1-12).
pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        _ => 28,
    }
}

/// Day of the week, 0 = Sunday.
pub fn weekday(y: i32, m: u32, d: u32) -> u32 {
    // Sakamoto's method.
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if m < 3 { y - 1 } else { y };
    ((y + y / 4 - y / 100 + y / 400 + T[(m - 1) as usize] + d as i32).rem_euclid(7)) as u32
}

/// The local date (year, month, day) of a unix time.
pub fn local_date(unix: f64) -> (i32, u32, u32) {
    let (y, m, d, _) = local_time(unix);
    (y, m, d)
}

/// The local date and minute of the day of a unix time.
pub fn local_time(unix: f64) -> (i32, u32, u32, u32) {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let t = ((unix * 10_000_000.0) as i64 + 116_444_736_000_000_000) as u64;
    let ft = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
    let mut utc = SYSTEMTIME::default();
    let mut loc = SYSTEMTIME::default();
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc).is_err() || SystemTimeToTzSpecificLocalTime(None, &utc, &mut loc).is_err() {
            return (1970, 1, 1, 0);
        }
    }
    (loc.wYear as i32, loc.wMonth as u32, loc.wDay as u32, loc.wHour as u32 * 60 + loc.wMinute as u32)
}

pub fn unix_now() -> f64 {
    let ft = unsafe { GetSystemTimeAsFileTime() };
    let t = ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64;
    filetime_to_unix(t as i64)
}

/// Convert 100-ns ticks since 1601 (FILETIME / WinRT DateTime) to Unix seconds.
pub fn filetime_to_unix(t: i64) -> f64 {
    (t as f64 - 116_444_736_000_000_000.0) / 10_000_000.0
}

/// "3:07" or "1:03:07"
pub fn fmt_dur(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Minutes-of-day to "9:30 AM" (or "09:30" on the 24-hour clock).
pub fn fmt_mod(m: u32) -> String {
    clock_full((m / 60) % 24, m % 60)
}

/// Fast displays: every 2nd (3rd...) refresh, so animations run at 60 to
/// about 90 frames a second. More can hardly be seen and costs the GPU as
/// much again.
fn refresh_step(hz: f64) -> i64 {
    ((hz / 60.0 + 0.05).floor() as i64).max(1)
}

/// When to draw again: `n` refreshes after the last time, however long the
/// drawing took; if that has passed already, at the next refresh. (Counted
/// from the end of drawing, 8 ms of it at 144 Hz gave 48 frames a second, not
/// 72.) Times are in the counter's ticks; `vblank` is any refresh.
fn next_refresh(last: i64, now: i64, vblank: i64, period: i64, n: i64) -> i64 {
    let coming = (now - vblank).div_euclid(period) + 1;
    let due = (last - vblank + period / 2).div_euclid(period) + n;
    // (Not a refresh of long ago, nor one from before a clock jump.)
    let slot = if due <= coming + n { due.max(coming) } else { coming };
    vblank + slot * period
}

#[cfg(test)]
mod refresh_tests {
    #[test]
    fn steps() {
        for (hz, n) in [(59.94, 1), (60.0, 1), (75.0, 1), (100.0, 1), (119.9, 2), (144.0, 2), (165.0, 2), (240.0, 4), (30.0, 1)] {
            assert_eq!(super::refresh_step(hz), n, "{hz}");
        }
    }

    #[test]
    fn a_frame_every_n_refreshes_whatever_it_took() {
        use super::next_refresh;
        // Drawn in less than two refreshes: every second one.
        for took in [5, 60, 110, 199] {
            assert_eq!(next_refresh(1000, 1000 + took, 0, 100, 2), 1200, "{took}");
        }
        // Too slow for that: the next there is.
        assert_eq!(next_refresh(1000, 1210, 0, 100, 2), 1300);
        // The first after a rest, and with the refreshes a little off.
        assert_eq!(next_refresh(1000, 90_050, 0, 100, 2), 90_100);
        assert_eq!(next_refresh(1003, 1080, 1, 100, 2), 1201);
        assert_eq!(next_refresh(998, 1080, 1, 100, 2), 1201);
        // Every refresh; and a clock that went back.
        assert_eq!(next_refresh(1000, 1050, 0, 100, 1), 1100);
        assert_eq!(next_refresh(90_000, 1050, 0, 100, 2), 1100);
    }
}

/// Sleep until just after the display's next refresh (from DWM's timing;
/// DwmFlush can wait ~250 ms when nothing else on screen changes). Falls
/// back to ~120 fps if the timing isn't available.
pub fn wait_refresh() {
    thread_local!(static LAST: std::cell::Cell<i64> = const { std::cell::Cell::new(0) });
    use windows::Win32::Graphics::Dwm::{DwmGetCompositionTimingInfo, DWM_TIMING_INFO};
    use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
    let mut secs = 1.0 / 120.0;
    unsafe {
        let mut ti = DWM_TIMING_INFO { cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32, ..Default::default() };
        let (mut now, mut freq) = (0i64, 0i64);
        if DwmGetCompositionTimingInfo(windows::Win32::Foundation::HWND::default(), &mut ti).is_ok() && QueryPerformanceCounter(&mut now).is_ok() && QueryPerformanceFrequency(&mut freq).is_ok() {
            let (period, vblank) = (ti.qpcRefreshPeriod as i64, ti.qpcVBlank as i64);
            // Sane refresh rates only (24..500 Hz).
            if freq > 0 && period > freq / 500 && period < freq / 24 {
                let n = refresh_step(freq as f64 / period as f64);
                let next = next_refresh(LAST.get(), now, vblank, period, n);
                LAST.set(next);
                secs = (next - now) as f64 / freq as f64 + 0.0005;
            }
        }
    }
    std::thread::sleep(std::time::Duration::from_secs_f64(secs));
}

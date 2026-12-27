//! A colour from your wallpaper, for the taskbar (Settings > Taskbar >
//! Theme). Only while that's chosen: the picture is read once, on a thread
//! of its own, and again only when the wallpaper changes.

use std::sync::Mutex;

use nookly_core::store::Settings;
use windows::Win32::UI::WindowsAndMessaging::{SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW};

/// What the colour was made from, and the colour: found, not yet taken.
static FOUND: Mutex<Option<(String, u32)>> = Mutex::new(None);

fn wanted(st: &Settings) -> bool {
    st.extra.get("bar_theme").is_some_and(|k| k == "wallpaper")
}

/// The wallpaper's file, and what tells it from the one before it.
fn current() -> Option<(String, String)> {
    let mut b = [0u16; 520];
    unsafe {
        SystemParametersInfoW(SPI_GETDESKWALLPAPER, b.len() as u32, Some(b.as_mut_ptr() as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).ok()?;
    }
    let path = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]);
    if path.is_empty() {
        // A plain colour.
        let c = unsafe { windows::Win32::Graphics::Gdi::GetSysColor(windows::Win32::Graphics::Gdi::COLOR_DESKTOP) };
        return Some((String::new(), format!("#{c:06x}")));
    }
    let m = std::fs::metadata(&path).ok()?;
    let at = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // (No path: it says nothing, and settings can be exported.)
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (&path, at, m.len()).hash(&mut h);
    Some((path, format!("{:016x}", h.finish())))
}

/// Look for a new wallpaper (when it's needed, and if it did change).
pub fn check(st: &Settings) {
    if !wanted(st) || crate::modules::agents::ISOLATED.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let Some((path, of)) = current() else { return };
    if st.extra.get("bar_wall_of") == Some(&of) {
        return;
    }
    std::thread::spawn(move || {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
        let c = if let Some(hex) = of.strip_prefix('#') {
            // (GetSysColor's order: blue, green, red.)
            let v = u32::from_str_radix(hex, 16).unwrap_or(0);
            tone(&[(v >> 16) as u8, (v >> 8) as u8, v as u8, 255])
        } else {
            let Ok(b) = std::fs::read(&path) else { return };
            let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let px = unsafe { crate::modules::music::decode_square(&b, 48) };
            if com.is_ok() {
                unsafe { CoUninitialize() };
            }
            let Some((_, _, px)) = px else { return };
            tone(&px)
        };
        if let Ok(mut f) = FOUND.lock() {
            *f = Some((of, c));
        }
        crate::app::wake();
    });
}

/// A colour that was found: into the settings (true: save them).
pub fn take(st: &mut Settings) -> bool {
    let Some((of, c)) = FOUND.lock().ok().and_then(|mut f| f.take()) else { return false };
    if !wanted(st) {
        return false;
    }
    st.extra.insert("bar_wall_of".into(), of);
    st.extra.insert("bar_wall".into(), format!("{c:06X}"));
    true
}

/// The picture's strongest colour (BGRA), as a deep background light text
/// is easy to read on.
fn tone(px: &[u8]) -> u32 {
    // By hue, in twelve parts; strong colours count more.
    let mut bins = [[0f32; 4]; 12];
    let mut grey = 0f32;
    for p in px.chunks_exact(4) {
        let (b, g, r) = (p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
        let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
        let chroma = hi - lo;
        if chroma < 0.08 {
            grey += 0.06;
            continue;
        }
        let h = if hi == r { (g - b) / chroma } else if hi == g { (b - r) / chroma + 2.0 } else { (r - g) / chroma + 4.0 };
        let bin = &mut bins[(h.rem_euclid(6.0) * 2.0) as usize % 12];
        for (t, v) in bin.iter_mut().zip([r, g, b, 1.0]) {
            *t += v * chroma;
        }
    }
    let top = bins.into_iter().max_by(|a, b| a[3].total_cmp(&b[3])).unwrap_or([0.0; 4]);
    if top[3] <= grey.max(0.001) {
        return 0x1E1F24;
    }
    let c = [top[0] / top[3], top[1] / top[3], top[2] / top[3]];
    let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    // The same hue, not too loud, and dark: 0.24 at its brightest.
    let sat = ((hi - lo) / hi.max(0.001)).clamp(0.35, 0.72);
    let v = 0.24;
    let ch = |x: f32| {
        let k = if hi > lo { (hi - x) / (hi - lo) } else { 0.0 };
        ((v * (1.0 - sat * k)) * 255.0).round() as u32
    };
    ch(c[0]) << 16 | ch(c[1]) << 8 | ch(c[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deep_colour_of_the_same_hue() {
        // Mostly grey, some blue: blue, dark enough for light text.
        let mut px = [128u8, 128, 128, 255].repeat(100);
        px.extend([240u8, 90, 20, 255].repeat(60));
        let c = tone(&px);
        let (r, g, b) = (c >> 16, c >> 8 & 255, c & 255);
        assert!(b > g && g > r, "{c:06x}");
        assert!(nookly_core::gfx::contrast(nookly_core::gfx::hex(c), nookly_core::gfx::hex(0xF5F5F7)) > 9.0);
        // No colour at all: a neutral one.
        assert_eq!(tone(&[90, 90, 90, 255].repeat(50)), 0x1E1F24);
        assert_eq!(tone(&[]), 0x1E1F24);
    }
}

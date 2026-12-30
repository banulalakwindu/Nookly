//! The programs that play sound and their volumes, as Windows' own mixer
//! has them: for the notch's Volume panel, and the taskbar's wheel over an
//! app. Read only when asked.

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::core::Interface;

/// One program's sound: its exe (None: Windows' own sounds).
pub struct Session {
    pub exe: Option<String>,
    pub vol: ISimpleAudioVolume,
}

/// A wheel's notch.
pub const NOTCH: f32 = 0.05;

fn exe_of(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        ok.then(|| String::from_utf16_lossy(&buf[..n as usize]))
    }
}

/// Where the sound goes by default.
pub fn device() -> Option<IMMDevice> {
    unsafe { CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?.GetDefaultAudioEndpoint(eRender, eConsole).ok() }
}

/// Everything with a volume of its own there. (Programs that closed, and
/// those that can't be read, aren't.)
pub fn sessions(dev: &IMMDevice) -> Vec<Session> {
    let mut out = Vec::new();
    unsafe {
        let mgr: Option<IAudioSessionManager2> = dev.Activate(CLSCTX_ALL, None).ok();
        let Some(list) = mgr.and_then(|m| m.GetSessionEnumerator().ok()) else { return out };
        for i in 0..list.GetCount().unwrap_or(0) {
            let Ok(ctl) = list.GetSession(i) else { continue };
            let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else { continue };
            if ctl.GetState().map_or(true, |s| s == AudioSessionStateExpired) {
                continue;
            }
            let exe = if ctl2.IsSystemSoundsSession().0 == 0 {
                None
            } else {
                let Some(e) = exe_of(ctl2.GetProcessId().unwrap_or(0)) else { continue };
                Some(e)
            };
            let Ok(vol) = ctl.cast::<ISimpleAudioVolume>() else { continue };
            out.push(Session { exe, vol });
        }
    }
    out
}

/// The level after turning the wheel this far (notches), in whole steps
/// when it's turned in whole ones.
pub fn turned(level: f32, notches: f32) -> f32 {
    let to = level + notches * NOTCH;
    let to = if notches.fract() == 0.0 { (to / NOTCH).round() * NOTCH } else { to };
    to.clamp(0.0, 1.0)
}

/// Turn one program's volume (all it plays), and the level now (0: it's
/// muted). None: it has no sound.
pub fn turn(list: &[Session], notches: f32) -> Option<f32> {
    let first = &list.first()?.vol;
    unsafe {
        let muted = first.GetMute().is_ok_and(|m| m.as_bool());
        // (Turned up it's heard again, from silence.)
        let level = turned(if muted && notches > 0.0 { 0.0 } else { first.GetMasterVolume().ok()? }, notches);
        for s in list {
            let _ = s.vol.SetMasterVolume(level, std::ptr::null());
            if muted && notches > 0.0 {
                let _ = s.vol.SetMute(false, std::ptr::null());
            }
        }
        Some(if muted && notches <= 0.0 { 0.0 } else { level })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_and_ends() {
        let near = |a: f32, b: f32| (a - b).abs() < 0.001;
        assert!(near(turned(0.5, 1.0), 0.55) && near(turned(0.5, -2.0), 0.40));
        // To the next whole step, wherever it was.
        assert!(near(turned(0.52, 1.0), 0.55));
        assert!(near(turned(0.98, 1.0), 1.0) && near(turned(0.02, -1.0), 0.0));
        // A wheel that turns in small parts.
        assert!(near(turned(0.5, 0.25), 0.5125));
        assert!(turn(&[], 1.0).is_none());
    }
}

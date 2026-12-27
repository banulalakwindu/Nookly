//! Waiting for Windows to say that something changed, instead of looking
//! again and again: a folder, a process that ends, any other signal. All of
//! it sleeps inside Windows, so it costs nothing until it happens.

use std::path::Path;

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;

/// Wakes a thread that sleeps in `wait`.
pub struct Bell(isize);

impl Bell {
    pub fn new() -> Bell {
        Bell(unsafe { CreateEventW(None, false, false, None) }.map_or(0, |h| h.0 as isize))
    }
    pub fn ring(&self) {
        unsafe {
            let _ = SetEvent(HANDLE(self.0 as *mut _));
        }
    }
}

impl Default for Bell {
    fn default() -> Bell {
        Bell::new()
    }
}

impl Drop for Bell {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(HANDLE(self.0 as *mut _));
        }
    }
}

/// A folder whose files come, go or are written to.
pub struct Folder(isize);

impl Folder {
    pub fn new(dir: &Path) -> Option<Folder> {
        let h = unsafe { FindFirstChangeNotificationW(&HSTRING::from(dir), false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE) }.ok()?;
        Some(Folder(h.0 as isize))
    }
    fn again(&self) {
        unsafe {
            let _ = FindNextChangeNotification(HANDLE(self.0 as *mut _));
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        unsafe {
            let _ = FindCloseChangeNotification(HANDLE(self.0 as *mut _));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Woke {
    Rung,
    Changed,
    Time,
}

/// Sleep until the bell rings, the folder changes or the time is up.
pub fn wait(bell: &Bell, folder: Option<&Folder>, ms: u32) -> Woke {
    let mut hs = vec![HANDLE(bell.0 as *mut _)];
    hs.extend(folder.map(|f| HANDLE(f.0 as *mut _)));
    match unsafe { WaitForMultipleObjects(&hs, false, ms) }.0 {
        0 => Woke::Rung,
        1 => {
            if let Some(f) = folder {
                f.again();
            }
            Woke::Changed
        }
        other => {
            if other != WAIT_TIMEOUT.0 {
                // (Never spin.)
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
            Woke::Time
        }
    }
}

type Call = Box<dyn Fn() + Send + Sync>;

struct Told {
    folder: Option<Folder>,
    call: Call,
}

/// Calls back (from a thread of Windows' own pool) each time a signal is
/// set, until dropped.
pub struct Signal {
    wait: HANDLE,
    told: *mut Told,
    /// A process handle of our own, to close.
    own: HANDLE,
}

impl Signal {
    fn start(h: HANDLE, own: HANDLE, folder: Option<Folder>, flags: WORKER_THREAD_FLAGS, call: Call) -> Option<Signal> {
        let told = Box::into_raw(Box::new(Told { folder, call }));
        let mut wait = HANDLE::default();
        unsafe {
            if RegisterWaitForSingleObject(&mut wait, h, Some(on_signal), Some(told as *const _), INFINITE, flags).is_err() {
                drop(Box::from_raw(told));
                if !own.is_invalid() {
                    let _ = CloseHandle(own);
                }
                return None;
            }
        }
        Some(Signal { wait, told, own })
    }

    /// An event that resets itself.
    pub fn event(h: HANDLE, call: impl Fn() + Send + Sync + 'static) -> Option<Signal> {
        Signal::start(h, HANDLE::default(), None, WT_EXECUTEDEFAULT, Box::new(call))
    }

    pub fn folder(dir: &Path, call: impl Fn() + Send + Sync + 'static) -> Option<Signal> {
        let f = Folder::new(dir)?;
        let h = HANDLE(f.0 as *mut _);
        Signal::start(h, HANDLE::default(), Some(f), WT_EXECUTEDEFAULT, Box::new(call))
    }

    /// Once, when the process ends.
    pub fn process(pid: u32, call: impl Fn() + Send + Sync + 'static) -> Option<Signal> {
        let h = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }.ok()?;
        Signal::start(h, h, None, WT_EXECUTEONLYONCE, Box::new(call))
    }
}

unsafe extern "system" fn on_signal(p: *mut core::ffi::c_void, _timed_out: bool) {
    let told = unsafe { &*(p as *const Told) };
    if let Some(f) = &told.folder {
        f.again();
    }
    (told.call)();
}

impl Drop for Signal {
    fn drop(&mut self) {
        unsafe {
            // (Waits for a call that's running, so it can't use what's gone.)
            let _ = UnregisterWaitEx(self.wait, Some(INVALID_HANDLE_VALUE));
            drop(Box::from_raw(self.told));
            if !self.own.is_invalid() {
                let _ = CloseHandle(self.own);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    fn temp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("nookly-watch-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_folder_tells_each_time() {
        let d = temp("signal");
        let (tx, rx) = channel();
        let tx = std::sync::Mutex::new(tx);
        let s = Signal::folder(&d, move || {
            let _ = tx.lock().unwrap().send(());
        }).unwrap();
        for k in 0..2 {
            std::fs::write(d.join(format!("{k}.txt")), "x").unwrap();
            assert!(rx.recv_timeout(Duration::from_secs(5)).is_ok());
            std::thread::sleep(Duration::from_millis(100));
            while rx.try_recv().is_ok() {}
        }
        drop(s);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_process_that_ends() {
        let mut c = std::process::Command::new("cmd").args(["/c", "ping -n 2 127.0.0.1 >nul"]).spawn().unwrap();
        let (tx, rx) = channel();
        let tx = std::sync::Mutex::new(tx);
        let _s = Signal::process(c.id(), move || {
            let _ = tx.lock().unwrap().send(());
        }).unwrap();
        assert!(rx.try_recv().is_err());
        assert!(rx.recv_timeout(Duration::from_secs(15)).is_ok());
        let _ = c.wait();
    }

    #[test]
    fn bell_folder_and_time() {
        let d = temp("wait");
        let (b, f) = (Bell::new(), Folder::new(&d).unwrap());
        assert_eq!(wait(&b, Some(&f), 20), Woke::Time);
        b.ring();
        assert_eq!(wait(&b, Some(&f), 1000), Woke::Rung);
        std::fs::write(d.join("a"), "x").unwrap();
        assert_eq!(wait(&b, Some(&f), 5000), Woke::Changed);
        let _ = std::fs::remove_dir_all(&d);
    }
}

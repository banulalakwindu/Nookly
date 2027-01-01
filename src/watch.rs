//! Waiting for Windows to say that something changed, instead of looking
//! again and again: a folder, a process that ends, any other signal. All of
//! it sleeps inside Windows, so it costs nothing until it happens.
//!
//! A folder tells at once about files that come, go or get another name. It
//! is NOT told of writing to a file that stays open: only once that's
//! flushed, minutes later or never. Such a file has to be looked at (`Notes`).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::{PBT_POWERSETTINGCHANGE, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK};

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

/// A folder whose files come and go.
struct Folder(isize);

impl Folder {
    fn new(dir: &Path) -> Option<Folder> {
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

/// Sleep until the bell rings or the time is up.
pub fn wait(bell: &Bell, ms: u32) -> Woke {
    match unsafe { WaitForSingleObject(HANDLE(bell.0 as *mut _), ms) } {
        WAIT_OBJECT_0 => Woke::Rung,
        other => {
            if other != WAIT_TIMEOUT {
                // (Never spin.)
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
            Woke::Time
        }
    }
}

/// Nobody can see the screen: it's off, or locked.
static AWAY: AtomicU8 = AtomicU8::new(0);
pub const SCREEN_OFF: u8 = 1;
pub const LOCKED: u8 = 2;

/// Remember that the screen went off (or was locked), or is back.
pub fn set_away(what: u8, on: bool) {
    if on { AWAY.fetch_or(what, Ordering::Relaxed) } else { AWAY.fetch_and(!what, Ordering::Relaxed) };
}

/// The display is off.
pub fn screen_off() -> bool {
    AWAY.load(Ordering::Relaxed) & SCREEN_OFF != 0
}

/// WM_POWERBROADCAST: remember it when it says that the display went off or
/// on. True: it did. (Said once, and never again: call this before anything
/// that could turn the message away.)
pub fn display(wp: WPARAM, lp: LPARAM) -> bool {
    use windows::Win32::System::Power::POWERBROADCAST_SETTING;
    use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
    if wp.0 as u32 != PBT_POWERSETTINGCHANGE {
        return false;
    }
    let Some(p) = (unsafe { (lp.0 as *const POWERBROADCAST_SETTING).as_ref() }) else { return false };
    let told = p.PowerSetting == GUID_CONSOLE_DISPLAY_STATE;
    if told {
        set_away(SCREEN_OFF, p.Data[0] == 0);
    }
    told
}

/// Hear (WM_WTSSESSION_CHANGE, for `session`) when the PC is locked.
pub fn hear_lock(hwnd: HWND) {
    unsafe {
        let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
    }
}

/// WM_WTSSESSION_CHANGE. True: it was locked or unlocked.
pub fn session(what: usize) -> bool {
    let (lock, unlock) = (WTS_SESSION_LOCK as usize, WTS_SESSION_UNLOCK as usize);
    if what == lock || what == unlock {
        set_away(LOCKED, what == lock);
    }
    what == lock || what == unlock
}

/// How long until the next look at the files.
fn every(away: u8, ms: u32) -> u32 {
    if away == 0 { ms } else { ms.max(60_000) }
}

/// Windows' own notification files, which it keeps open: they show that a
/// notification came within a few milliseconds, but nothing tells an ordinary
/// app so (the listener's event is only for apps from the Store).
pub struct Notes {
    log: HSTRING,
    main: HSTRING,
    open: Option<File>,
    last: Option<[u32; 6]>,
    read_at: Instant,
    /// After the last change, once more: the list can be late.
    late: Option<Instant>,
}

/// A file that's only asked when it was written to. Kept open for a minute:
/// opening it is forty times the work of asking. It's in nobody's way: others
/// can write to it, rename and delete it all the same.
struct File {
    h: HANDLE,
    at: Instant,
}

impl File {
    fn open(path: &HSTRING) -> Option<File> {
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
        let h = unsafe { CreateFileW(path, FILE_READ_ATTRIBUTES.0, share, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) }.ok()?;
        Some(File { h, at: Instant::now() })
    }
    /// When it was last written to, its size, and which file it is. None:
    /// it was deleted.
    fn written(&self) -> Option<[u32; 6]> {
        let mut d = BY_HANDLE_FILE_INFORMATION::default();
        unsafe { GetFileInformationByHandle(self.h, &mut d) }.ok()?;
        let t = d.ftLastWriteTime;
        (d.nNumberOfLinks > 0).then_some([t.dwLowDateTime, t.dwHighDateTime, d.nFileSizeLow, d.nFileSizeHigh, d.nFileIndexLow, d.nFileIndexHigh])
    }
}

impl Drop for File {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.h);
        }
    }
}

impl Default for Notes {
    fn default() -> Notes {
        Notes::new(PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Notifications"))
    }
}

impl Notes {
    fn new(dir: PathBuf) -> Notes {
        let at = |f: &str| HSTRING::from(dir.join(f).as_path());
        Notes { log: at("wpndatabase.db-wal"), main: at("wpndatabase.db"), open: None, last: None, read_at: Instant::now(), late: None }
    }

    /// Written to since the last time it was asked?
    pub fn changed(&mut self) -> bool {
        let mut now = self.open.as_ref().filter(|f| f.at.elapsed().as_secs() < 60).and_then(File::written);
        if now.is_none() {
            // (Everything new goes to the log first.)
            self.open = File::open(&self.log).or_else(|| File::open(&self.main));
            now = self.open.as_ref().and_then(File::written);
        }
        let news = now != self.last;
        self.last = now;
        news
    }

    /// Sleep until there may be a new one, looking every `ms` (each minute
    /// with the screen off or locked), or until the bell rings. The list is
    /// worth reading every ten minutes in any case.
    pub fn wait(&mut self, bell: &Bell, ms: u32) -> Woke {
        loop {
            let woke = wait(bell, every(AWAY.load(Ordering::Relaxed), ms));
            let news = self.changed();
            // (Without the files there's only the list itself.)
            let most = if self.last.is_some() { 600 } else { 3 };
            if news {
                self.late = Some(Instant::now() + Duration::from_millis(2500));
            }
            let late = !news && self.late.take_if(|t| *t <= Instant::now()).is_some();
            if woke == Woke::Rung || news || late || self.read_at.elapsed().as_secs() >= most {
                self.read_at = Instant::now();
                return if news { Woke::Changed } else { woke };
            }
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
    fn bell_and_time() {
        let b = Bell::new();
        assert_eq!(wait(&b, 20), Woke::Time);
        b.ring();
        assert_eq!(wait(&b, 1000), Woke::Rung);
        // Once a second for somebody who's there, else each minute.
        assert_eq!([every(0, 1000), every(SCREEN_OFF, 1000), every(LOCKED, 1000)], [1000, 60_000, 60_000]);
    }

    #[test]
    fn a_file_kept_open_is_noticed_each_time() {
        use std::io::Write;
        let d = temp("notes");
        // (Never closed or flushed, as Windows keeps its own.)
        let mut f = std::fs::File::create(d.join("wpndatabase.db-wal")).unwrap();
        let (b, mut n) = (Bell::new(), Notes::new(d.clone()));
        assert!(n.changed() && !n.changed());
        for _ in 0..10 {
            f.write_all(b"x").unwrap();
            let t = Instant::now();
            assert_eq!(n.wait(&b, 20), Woke::Changed);
            assert!(t.elapsed().as_millis() < 1000);
        }
        // Once more a while after the last one, then no more.
        assert_eq!(n.wait(&b, 100), Woke::Time);
        assert!(n.late.is_none() && n.read_at.elapsed().as_millis() < 1000);
        b.ring();
        assert_eq!(n.wait(&b, 5000), Woke::Rung);
        // Deleted and made again while it's being watched: no trouble.
        drop(f);
        std::fs::remove_file(d.join("wpndatabase.db-wal")).unwrap();
        assert!(n.changed() && n.last.is_none());
        std::fs::write(d.join("wpndatabase.db-wal"), "x").unwrap();
        assert!(n.changed() && !n.changed());
        std::fs::rename(d.join("wpndatabase.db-wal"), d.join("old")).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }
}

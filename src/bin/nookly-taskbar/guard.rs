//! Windows' own taskbar comes back, whatever happens to Nookly.
//!
//! Nookly Taskbar puts it back when it quits or crashes, and the notch does
//! when the taskbar is ended. When both are ended at once (End process tree,
//! an uninstaller that kills and deletes) nobody was left to do it. So while
//! Windows' taskbar is hidden, this program runs a second time as a tiny
//! guard: it sleeps until the first one ends, puts Windows' taskbar back if
//! that's still needed, and ends too.
//!
//! It's started through a go-between that ends right away, so it isn't in
//! the taskbar's process tree. It keeps what it has to know in memory, so
//! nothing on disk is needed by then. No window, no hook, nothing that
//! starts by itself: with Nookly Taskbar off there's no guard.

use nookly_core::shell;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SHUTTINGDOWN};
use windows::core::w;

/// `--guard <pid> <how its auto-hide was>`: the go-between.
const START: &str = "--guard";
/// The guard itself (same arguments).
const WAIT: &str = "--guard-wait";
/// Only write down that it would act (trying it out beside Windows' own).
const DRY: &str = "--dry";

/// Watch over this process.
pub fn start(dry: bool) {
    let was = shell::was_autohide();
    run_self(&[START, &std::process::id().to_string(), if was { "1" } else { "0" }, if dry { DRY } else { "" }]);
}

fn run_self(args: &[&str]) {
    use std::os::windows::process::CommandExt;
    if let Ok(exe) = std::env::current_exe() {
        // (Not in the program's folder, which could then not be removed.)
        let _ = std::process::Command::new(exe).args(args.iter().filter(|a| !a.is_empty())).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW.0).spawn();
    }
}

/// Started as the go-between or the guard? Does it, and returns true.
pub fn run(args: &[String]) -> bool {
    let at = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    match at(1) {
        START => run_self(&[WAIT, at(2), at(3), at(4)]),
        WAIT => {
            if let Ok(pid) = at(2).parse() {
                watch(pid, at(3) == "1", at(4) == DRY);
            }
        }
        _ => return false,
    }
    true
}

fn watch(pid: u32, was_autohide: bool, dry: bool) {
    shell::trim_memory();
    let mut exit = 1;
    unsafe {
        // (No such process: it has ended already.)
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            WaitForSingleObject(h, INFINITE);
            let _ = GetExitCodeProcess(h, &mut exit);
            let _ = CloseHandle(h);
        }
    }
    // Ended as it should: nothing left to do.
    if !needed(exit, shell::hidden_by_us(), false, false) {
        return;
    }
    // The notch may start it again right away (that one has its own guard).
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let another = unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, w!("Local\\Nookly.Taskbar")).map(|h| CloseHandle(h)).is_ok() };
    let off = unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } != 0;
    if needed(exit, shell::hidden_by_us(), another && !dry, off) {
        if dry {
            let _ = std::fs::write(std::env::temp_dir().join(format!("nookly-guard-{pid}.txt")), if was_autohide { "auto-hide" } else { "shown" });
        } else {
            shell::restore_to(was_autohide);
        }
    }
}

/// Does Windows' taskbar need putting back? `exit`: how the program ended
/// (0: by itself), `hidden`: its note says it's still hidden (the note may
/// be gone with the data folder), `another`: it runs again, `off`: Windows
/// is shutting down (it stays as it is then: Nookly takes over again).
fn needed(exit: u32, hidden: bool, another: bool, off: bool) -> bool {
    (hidden || exit != 0) && !another && !off
}

#[cfg(test)]
mod tests {
    use super::needed;

    #[test]
    fn only_when_nobody_else_did() {
        assert!(!needed(0, false, false, false), "quit by itself");
        assert!(needed(1, true, false, false), "killed");
        assert!(needed(1, false, false, false), "killed, and its files deleted");
        assert!(needed(0, true, false, false), "killed by a tool that says 0");
        assert!(!needed(1, true, true, false), "the notch started it again");
        assert!(!needed(1, true, false, true), "shutting down");
    }
}

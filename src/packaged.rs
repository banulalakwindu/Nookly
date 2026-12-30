//! Nookly from the Microsoft Store: the same exes, installed by Windows as a
//! package (`store/`). Windows then updates and uninstalls it, its folder is
//! read-only (so the add-ons come inside it, switched off), "Start with
//! Windows" is a startup task Windows manages, and its data goes when it's
//! uninstalled. The rest of Nookly only asks `is()`.

use std::path::PathBuf;
use std::sync::OnceLock;

use windows::ApplicationModel::{StartupTask, StartupTaskState};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Storage::Packaging::Appx::{GetCurrentPackageFamilyName, GetCurrentPackagePath};
use windows::core::{HSTRING, PWSTR};

/// The startup task's id in the package manifest.
const TASK: &str = "NooklyStartup";

/// Our package's family name (its data folder is named after it). None:
/// a normal install. A program started by some other packaged app can carry
/// that app's identity, so the package also has to be where this exe is.
fn family() -> Option<&'static str> {
    static FAMILY: OnceLock<Option<String>> = OnceLock::new();
    FAMILY
        .get_or_init(|| unsafe {
            let mut path = [0u16; 1024];
            let mut n = path.len() as u32;
            if GetCurrentPackagePath(&mut n, Some(PWSTR(path.as_mut_ptr()))) != ERROR_SUCCESS {
                return None;
            }
            let folder = String::from_utf16_lossy(&path[..(n as usize).saturating_sub(1)]).to_lowercase();
            let exe = std::env::current_exe().ok()?.display().to_string().to_lowercase();
            if folder.is_empty() || !exe.trim_start_matches(r"\\?\").starts_with(folder.trim_start_matches(r"\\?\")) {
                return None;
            }
            let mut name = [0u16; 256];
            let mut n = name.len() as u32;
            (GetCurrentPackageFamilyName(&mut n, Some(PWSTR(name.as_mut_ptr()))) == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&name[..(n as usize).saturating_sub(1)]))
        })
        .as_deref()
}

/// This is the Microsoft Store's Nookly.
pub fn is() -> bool {
    family().is_some()
}

/// Where the package's data really is. (Windows quietly sends what a package
/// writes in %APPDATA% here; named in full, File Explorer finds it too.)
pub fn data_dir() -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var("LOCALAPPDATA").ok()?);
    Some(base.join("Packages").join(family()?).join("LocalCache").join("Roaming").join("Nookly"))
}

/// The command other programs can start this Nookly with: the package's own
/// folder is a new one after every update, its alias stays.
pub fn alias() -> Option<PathBuf> {
    family()?;
    Some(PathBuf::from(std::env::var("LOCALAPPDATA").ok()?).join(r"Microsoft\WindowsApps\nookly.exe"))
}

/// (On a thread of its own: these wait for Windows, which the window's
/// thread mustn't do.)
fn task<T: Send + 'static>(f: impl FnOnce(StartupTask) -> windows::core::Result<T> + Send + 'static) -> Option<T> {
    std::thread::spawn(move || StartupTask::GetAsync(&HSTRING::from(TASK)).and_then(|op| op.join()).and_then(f).ok()).join().ok()?
}

fn on(s: StartupTaskState) -> bool {
    s == StartupTaskState::Enabled || s == StartupTaskState::EnabledByPolicy
}

pub fn startup_enabled() -> bool {
    task(|t| t.State()).is_some_and(on)
}

/// Switch "Start with Windows". False: Windows didn't allow it (it was
/// switched off in Windows' own Settings, and only there it can go on again).
pub fn set_startup(want: bool) -> bool {
    task(move |t| {
        if want {
            t.RequestEnableAsync()?.join()
        } else {
            t.Disable()?;
            t.State()
        }
    })
    .is_some_and(|s| on(s) == want)
}

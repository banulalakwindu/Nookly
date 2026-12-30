//! Nookly from the Microsoft Store: the same exes, installed by Windows as a
//! package (`store/`). Windows then updates and uninstalls it, its folder is
//! read-only (so the add-ons come inside it, switched off), "Start with
//! Windows" is a startup task Windows manages, and its data goes when it's
//! uninstalled. The rest of Nookly only asks `is()`.

use std::path::PathBuf;
use std::sync::OnceLock;

use windows::ApplicationModel::{StartupTask, StartupTaskState};
use windows::Services::Store::{StoreContext, StorePackageUpdate, StorePackageUpdateState};
use windows::Win32::Foundation::{ERROR_SUCCESS, HWND};
use windows::Win32::Storage::Packaging::Appx::{GetCurrentPackageFamilyName, GetCurrentPackagePath};
use windows::Win32::System::Recovery::{REGISTER_APPLICATION_RESTART_FLAGS, RESTART_NO_CRASH, RESTART_NO_HANG, RESTART_NO_REBOOT, RegisterApplicationRestart};
use windows::Win32::UI::Shell::IInitializeWithWindow;
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR};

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

// ------------------------------------------------------------------ updates

/// An update the Store has for this Nookly.
pub struct StoreUpdate {
    /// Its version, when the Store says one newer than `than` in `check`.
    pub version: Option<String>,
    /// Marked "mandatory" in Partner Center: Nookly reminds again.
    pub important: bool,
    packages: Vec<StorePackageUpdate>,
}

/// How installing it ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Installed {
    /// (Windows usually closes Nookly before this is told.)
    Done,
    /// The user said no to Windows' question.
    Canceled,
    Failed(&'static str),
}

/// The Store, asking its questions in front of our window.
fn store(hwnd: HWND) -> windows::core::Result<StoreContext> {
    let store = StoreContext::GetDefault()?;
    unsafe { store.cast::<IInitializeWithWindow>()?.Initialize(hwnd)? };
    Ok(store)
}

/// Ask the Store for an update of this Nookly; `done` gets the answer on
/// another thread. Call it on the window's thread. (The Store answers anew
/// at most every 30 minutes and ten times a day, else with what it last
/// knew.)
pub fn check(hwnd: HWND, than: (u32, u32, u32), done: impl FnOnce(Result<Option<StoreUpdate>, String>) + Send + 'static) {
    let asked = store(hwnd).and_then(|s| s.GetAppAndOptionalStorePackageUpdatesAsync());
    std::thread::spawn(move || {
        let found = asked.and_then(|op| op.join()).map(|list| list.into_iter().collect::<Vec<_>>());
        done(match found {
            Ok(packages) if packages.is_empty() => Ok(None),
            Ok(packages) => {
                let version = packages.iter().filter_map(|p| p.Package().ok()?.Id().ok()?.Version().ok()).map(|v| (v.Major as u32, v.Minor as u32, v.Build as u32)).filter(|v| *v > than).max();
                Ok(Some(StoreUpdate {
                    version: version.map(|(a, b, c)| format!("{a}.{b}.{c}")),
                    important: packages.iter().any(|p| p.Mandatory().unwrap_or(false)),
                    packages,
                }))
            }
            Err(_) => Err("the Microsoft Store didn't answer".into()),
        });
    });
}

/// Install it: Windows asks first, downloads it, closes Nookly and starts
/// the new one (`restart_after_update`). Call it on the window's thread;
/// `done` runs on another.
pub fn install(hwnd: HWND, update: &StoreUpdate, done: impl FnOnce(Installed) + Send + 'static) {
    let list: windows_collections::IIterable<StorePackageUpdate> = update.packages.iter().cloned().map(Some).collect::<Vec<_>>().into();
    let asked = store(hwnd).and_then(|s| s.RequestDownloadAndInstallStorePackageUpdatesAsync(&list));
    std::thread::spawn(move || {
        done(match asked.and_then(|op| op.join()).and_then(|r| r.OverallState()) {
            Ok(StorePackageUpdateState::Completed) => Installed::Done,
            Ok(StorePackageUpdateState::Canceled) => Installed::Canceled,
            Ok(StorePackageUpdateState::ErrorLowBattery) => Installed::Failed("The battery is too low, plug in first"),
            Ok(StorePackageUpdateState::ErrorWiFiRecommended | StorePackageUpdateState::ErrorWiFiRequired) => Installed::Failed("The Store wants Wi-Fi for this"),
            _ => Installed::Failed("The Microsoft Store couldn't install it"),
        });
    });
}

/// Let Windows start Nookly again after it closed it for an update (the
/// Store's own automatic ones too), but not after a crash or a reboot.
pub fn restart_after_update() {
    if is() {
        let flags = REGISTER_APPLICATION_RESTART_FLAGS(RESTART_NO_CRASH.0 | RESTART_NO_HANG.0 | RESTART_NO_REBOOT.0);
        let _ = unsafe { RegisterApplicationRestart(PCWSTR::null(), flags) };
    }
}

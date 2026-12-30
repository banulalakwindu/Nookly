//! Update checker (no tab). Shortly after start and then twice a day it asks
//! GitHub for the latest release: first the API, and if that refuses (it
//! allows 60 requests an hour per internet address, and many ISPs share one
//! address between lots of customers) the normal release pages. If it's newer, it shows a toast with
//! Update / Later / Skip. "Update" downloads the installer, runs it silently
//! and quits; the installer upgrades in place and starts Nookly again.
//!
//! The Microsoft Store's Nookly looks and asks the same, but the Store is
//! asked instead of GitHub, and it installs the update (`packaged.rs`).
//!
//! Each version is offered once. After that a dot in Settings (and the button
//! in Settings > General) stays until it's installed or skipped. Only an
//! important one is offered again, once a day: its release notes have the
//! line `<!-- important -->`, or it's "mandatory" in Partner Center.

use std::sync::{Arc, Mutex};

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::app::WM_APP_WAKE;
use crate::gfx::*;
use crate::http;
use crate::modules::{Ctx, Module, Rel, Toast};
use crate::time::unix_now;

pub const REPO: &str = "banulalakwindu/Nookly";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Action ids. `A_CHECK_NOW` is also sent by the tray menu.
pub const A_CHECK_NOW: u32 = 1;
const A_UPDATE: u32 = 2;
const A_LATER: u32 = 3;
const A_SKIP: u32 = 4;
const A_OPEN_PAGE: u32 = 5;
/// The button in Settings while an update waits.
pub const A_INSTALL: u32 = 6;

const FIRST_CHECK_AFTER: f64 = 20.0;
const CHECK_EVERY: f64 = 12.0 * 3600.0;
/// After a failed automatic check, try again this soon.
const RETRY_AFTER: f64 = 3600.0;
/// An important update is offered again after this (a little under a day, so
/// every second check does it).
const REMIND_AFTER: f64 = 23.0 * 3600.0;
/// In a GitHub release's notes (not shown there): offer it again every day.
const IMPORTANT_MARK: &str = "<!-- important -->";

/// Settings: the version that waits to be installed (the dot), the last one
/// offered, and when.
const WAITING: &str = "update_waiting";
const SEEN: &str = "update_seen";
const SEEN_AT: &str = "update_seen_at";
/// The Store has an update but doesn't say which: it's "the one after this".
const AFTER: &str = concat!("after-", env!("CARGO_PKG_VERSION"));

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub page: String,
    pub installer: Option<Installer>,
    /// Worth reminding of again (see the top of this file).
    pub important: bool,
}

impl Release {
    /// "Nookly 1.2.3", or just "Nookly" when the Store didn't say.
    fn name(&self) -> String {
        if self.version == AFTER { "Nookly".into() } else { format!("Nookly {}", self.version) }
    }
}

/// The release's installer and what to check the download against.
#[derive(Clone, Debug, PartialEq)]
pub struct Installer {
    pub url: String,
    pub size: Option<u64>,
    /// Lowercase hex SHA-256, as GitHub publishes for every release file.
    pub sha256: Option<String>,
}

#[derive(Clone, Debug)]
enum State {
    Idle,
    Checking { manual: bool },
    Found { rel: Release, manual: bool },
    UpToDate { manual: bool },
    Failed { manual: bool, why: String },
    Downloading(Release),
    Ready(String),
    DownloadFailed(Release, String),
    /// The Store is done with it.
    Store(crate::packaged::Installed),
}

/// "v0.1.10" -> (0, 1, 10)
pub fn parse_version(s: &str) -> Option<(u32, u32, u32)> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let core = s.split(['-', '+']).next()?;
    let mut it = core.split('.').map(|p| p.parse::<u32>());
    let a = it.next()?.ok()?;
    let b = it.next().unwrap_or(Ok(0)).ok()?;
    let c = it.next().unwrap_or(Ok(0)).ok()?;
    Some((a, b, c))
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// The update that waits to be installed: Some("1.2.3"), or Some("") when the
/// Store didn't say which. (One left from before this version is over.)
pub fn waiting(st: &crate::store::Settings) -> Option<&str> {
    match st.extra.get(WAITING)?.as_str() {
        AFTER => Some(""),
        v => is_newer(v, VERSION).then_some(v),
    }
}

/// Offer it now? Always when the user asked, else once for each version (and
/// an important one again after a day).
pub fn offer_now(rel: &Release, manual: bool, skipped: &str, seen: &str, since: f64) -> bool {
    manual || if rel.important { rel.version != seen || since >= REMIND_AFTER } else { rel.version != skipped && rel.version != seen }
}

/// Parse the GitHub "latest release" JSON.
pub fn parse_release(body: &[u8]) -> Option<Release> {
    let v: serde_json::Value = serde_json::from_slice(body).ok()?;
    if v.get("draft").and_then(|d| d.as_bool()).unwrap_or(false) || v.get("prerelease").and_then(|d| d.as_bool()).unwrap_or(false) {
        return None;
    }
    let version = v.get("tag_name")?.as_str()?.trim_start_matches(['v', 'V']).to_string();
    let page = v.get("html_url").and_then(|u| u.as_str()).unwrap_or("").to_string();
    let installer = v.get("assets").and_then(|a| a.as_array()).and_then(|assets| {
        assets.iter().find_map(|a| {
            let name = a.get("name")?.as_str()?.to_lowercase();
            if name.starts_with("nooklysetup") && name.ends_with(".exe") {
                Some(Installer {
                    url: a.get("browser_download_url")?.as_str()?.to_string(),
                    size: a.get("size").and_then(|s| s.as_u64()),
                    sha256: a.get("digest").and_then(|d| d.as_str()).and_then(|d| d.strip_prefix("sha256:")).map(|d| d.to_lowercase()),
                })
            } else {
                None
            }
        })
    });
    let important = v.get("body").and_then(|b| b.as_str()).is_some_and(|b| b.contains(IMPORTANT_MARK));
    Some(Release { version, page, installer, important })
}

/// Blocking: ask GitHub for the latest release (API first, then the pages).
pub fn fetch_latest() -> std::result::Result<Release, String> {
    fetch_api().or_else(|e| {
        crate::app::dlog(format!("update: API check failed ({e}), trying the release pages"));
        fetch_web().map_err(|_| e)
    })
}

pub fn fetch_api() -> std::result::Result<Release, String> {
    let r = http::get("api.github.com", &format!("/repos/{REPO}/releases/latest")).ok_or("no connection")?;
    match r.status {
        200 => parse_release(&r.body).ok_or_else(|| "unexpected reply".to_string()),
        404 => Err("no releases yet".into()),
        403 | 429 => Err("GitHub is busy, try again later".into()),
        s => Err(format!("GitHub replied {s}")),
    }
}

/// The same answer from the normal web pages, which aren't rate-limited
/// like the API: /releases/latest redirects to the newest release's tag, and
/// its asset list links the installer next to its SHA-256.
pub fn fetch_web() -> std::result::Result<Release, String> {
    let r = http::get_no_redirect("github.com", &format!("/{REPO}/releases/latest")).ok_or("no connection")?;
    let loc = r.location.ok_or_else(|| format!("GitHub replied {}", r.status))?;
    let tag = loc.split("/releases/tag/").nth(1).map(|t| t.trim().trim_end_matches('/').to_string()).filter(|t| !t.is_empty()).ok_or("no releases yet")?;
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    parse_version(&version).ok_or("unexpected reply")?;
    let page = format!("https://github.com/{REPO}/releases/tag/{tag}");
    let installer = http::get("github.com", &format!("/{REPO}/releases/expanded_assets/{tag}"))
        .filter(|r| r.status == 200)
        .and_then(|r| parse_assets_html(&String::from_utf8_lossy(&r.body), &tag));
    // (The notes aren't read here: never important this way.)
    Some(Release { version, page, installer, important: false }).ok_or_else(|| "unexpected reply".into())
}

/// Find the installer link (and its SHA-256) in a release's asset list HTML.
pub fn parse_assets_html(html: &str, tag: &str) -> Option<Installer> {
    asset_in_html(html, tag, |name| name.starts_with("nooklysetup") && name.ends_with(".exe"))
}

/// Find a file (by its lowercase name) in a release's asset list HTML.
fn asset_in_html(html: &str, tag: &str, wanted: impl Fn(&str) -> bool) -> Option<Installer> {
    let prefix = format!("/{REPO}/releases/download/{tag}/");
    let mut rest = html;
    while let Some(i) = rest.find(&prefix) {
        let after = &rest[i..];
        let end = after.find('"')?;
        let path = &after[..end];
        let name = path.rsplit('/').next().unwrap_or("").to_lowercase();
        if wanted(&name) {
            // The digest sits in the same row, before the next file's link.
            let row = &after[end..];
            let row = &row[..row[1..].find(&prefix).map_or(row.len(), |n| n + 1)];
            let sha256 = row.find("sha256:").map(|k| row[k + 7..].chars().take_while(|c| c.is_ascii_hexdigit()).collect::<String>().to_lowercase()).filter(|h| h.len() == 64);
            return Some(Installer { url: format!("https://github.com{path}"), size: None, sha256 });
        }
        rest = &after[prefix.len()..];
    }
    None
}

/// Lowercase hex SHA-256 (Windows' own implementation).
pub fn sha256_hex(data: &[u8]) -> String {
    use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
    let mut out = [0u8; 32];
    unsafe {
        let _ = BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out);
    }
    out.iter().map(|b| format!("{b:02x}")).collect()
}

/// Blocking: download the release installer to %TEMP% and check it: the
/// SHA-256 GitHub publishes for it, and a Windows exe header.
pub fn download_installer(rel: &Release) -> std::result::Result<std::path::PathBuf, String> {
    let inst = rel.installer.clone().ok_or("release has no installer")?;
    let (host, path) = split_url(&inst.url).ok_or("bad download link")?;
    let r = http::get(&host, &path).ok_or("download failed")?;
    if r.status != 200 {
        return Err(format!("download failed ({})", r.status));
    }
    if !r.body.starts_with(b"MZ") {
        return Err("downloaded file isn't an installer".into());
    }
    match &inst.sha256 {
        Some(want) if sha256_hex(&r.body) == *want => {}
        Some(_) => return Err("downloaded file doesn't match the release".into()),
        // Never run what can't be checked.
        None => return Err("the download couldn't be checked, try again later".into()),
    }
    let p = std::env::temp_dir().join(format!("NooklySetup-{}.exe", rel.version));
    std::fs::write(&p, &r.body).map_err(|e| e.to_string())?;
    Ok(p)
}

// ------------------------------------------------------------------ add-ons

/// Getting an add-on: not now, downloading, or what went wrong.
#[derive(Clone, Debug, PartialEq)]
pub enum AddOn {
    Idle,
    Busy,
    Failed(String),
}

/// An add-on Nookly can download next to itself (the taskbar, Ambience):
/// its release file is `<asset>-<version>.exe`, installed as `exe`, and
/// `version_file` says which version is here.
pub struct AddOnKind {
    pub asset: &'static str,
    pub exe: &'static str,
    pub version_file: &'static str,
    pub state: &'static std::sync::Mutex<AddOn>,
}

impl AddOnKind {
    /// Where its download stands.
    pub fn state(&self) -> AddOn {
        self.state.lock().unwrap().clone()
    }

    pub fn busy(&self) -> bool {
        *self.state.lock().unwrap() == AddOn::Busy
    }
}

pub static ADDON: std::sync::Mutex<AddOn> = std::sync::Mutex::new(AddOn::Idle);
pub static AMBIENCE_STATE: std::sync::Mutex<AddOn> = std::sync::Mutex::new(AddOn::Idle);

pub static TASKBAR: AddOnKind = AddOnKind { asset: "NooklyTaskbar", exe: "nookly-taskbar.exe", version_file: "taskbar_version.txt", state: &ADDON };
pub static AMBIENCE: AddOnKind = AddOnKind { asset: "NooklyAmbience", exe: "nookly-ambience.exe", version_file: "ambience_version.txt", state: &AMBIENCE_STATE };

/// The add-on file of this version in its release: (link, SHA-256). The
/// API gives the file's SHA-256 (it may refuse: see `fetch_latest`), and so
/// do the release pages.
fn addon_asset(kind: &AddOnKind, version: &str) -> (String, Option<String>) {
    let name = format!("{}-{version}.exe", kind.asset);
    let sha = http::get("api.github.com", &format!("/repos/{REPO}/releases/tags/v{version}")).filter(|r| r.status == 200).and_then(|r| {
        let v: serde_json::Value = serde_json::from_slice(&r.body).ok()?;
        v.get("assets")?.as_array()?.iter().find(|a| a.get("name").and_then(|n| n.as_str()) == Some(name.as_str()))?.get("digest")?.as_str()?.strip_prefix("sha256:").map(|d| d.to_lowercase())
    });
    let sha = sha.or_else(|| {
        let tag = format!("v{version}");
        let r = http::get("github.com", &format!("/{REPO}/releases/expanded_assets/{tag}")).filter(|r| r.status == 200)?;
        let lower = name.to_lowercase();
        asset_in_html(&String::from_utf8_lossy(&r.body), &tag, |n| n == lower)?.sha256
    });
    (format!("https://github.com/{REPO}/releases/download/v{version}/{name}"), sha)
}

/// Download an add-on of this Nookly's version and install it next to
/// Nookly (`dest`), in the background. It's checked: a Windows exe, and the
/// SHA-256 GitHub publishes for it. `done` runs when it's there.
pub fn get_addon(kind: &'static AddOnKind, dest: std::path::PathBuf, done: impl FnOnce() + Send + 'static) {
    {
        let mut g = kind.state.lock().unwrap();
        if *g == AddOn::Busy {
            return;
        }
        *g = AddOn::Busy;
    }
    std::thread::spawn(move || {
        let version = env!("CARGO_PKG_VERSION");
        let got = (|| -> std::result::Result<(), String> {
            let (url, sha) = addon_asset(kind, version);
            let (host, path) = split_url(&url).ok_or("bad download link")?;
            let r = http::get(&host, &path).ok_or("no connection")?;
            if r.status != 200 {
                return Err(if r.status == 404 { "not in this version's release".into() } else { format!("download failed ({})", r.status) });
            }
            if !r.body.starts_with(b"MZ") || r.body.len() < 100_000 {
                return Err("the download isn't the add-on".into());
            }
            // Never install what can't be checked.
            let want = sha.ok_or("the download couldn't be checked, try again later")?;
            if sha256_hex(&r.body) != want {
                return Err("the download doesn't match the release".into());
            }
            // Written beside it first, then swapped in (a running old one
            // can't be overwritten, but it can be renamed away).
            let tmp = dest.with_extension("new");
            std::fs::write(&tmp, &r.body).map_err(|e| e.to_string())?;
            let old = dest.with_extension("old");
            let _ = std::fs::remove_file(&old);
            if dest.exists() {
                let _ = std::fs::rename(&dest, &old);
            }
            if let Err(e) = std::fs::rename(&tmp, &dest) {
                // The old one stays.
                let _ = std::fs::rename(&old, &dest);
                return Err(e.to_string());
            }
            let _ = std::fs::remove_file(&old);
            // Which version is here (the add-on also writes it, but only
            // once it has started).
            crate::store::write(kind.version_file, version);
            Ok(())
        })();
        *kind.state.lock().unwrap() = match got {
            Ok(()) => AddOn::Idle,
            Err(e) => AddOn::Failed(e),
        };
        done();
        crate::app::wake();
    });
}

fn split_url(url: &str) -> Option<(String, String)> {
    let rest = url.strip_prefix("https://")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    Some((host.to_string(), format!("/{path}")))
}

fn wake(h: isize) {
    unsafe {
        let _ = PostMessageW(Some(HWND(h as *mut _)), WM_APP_WAKE, WPARAM(0), LPARAM(0));
    }
}

pub struct Updater {
    hwnd: isize,
    state: Arc<Mutex<State>>,
    started: f64,
    next_check: f64,
    /// Version the user chose to skip (settings `update_skip`).
    skip: String,
    /// What the Store has for us (the Store's Nookly only).
    store: Arc<Mutex<Option<crate::packaged::StoreUpdate>>>,
    /// The release offered in the last toast (what Update/Skip act on).
    offer: Option<Release>,
}

impl Updater {
    pub fn new(hwnd: HWND) -> Updater {
        crate::packaged::restart_after_update();
        let skip = crate::store::Settings::load().extra.get("update_skip").cloned().unwrap_or_default();
        Updater {
            hwnd: hwnd.0 as isize,
            state: Arc::new(Mutex::new(State::Idle)),
            started: unix_now(),
            next_check: unix_now() + FIRST_CHECK_AFTER,
            skip,
            store: Arc::new(Mutex::new(None)),
            offer: None,
        }
    }

    fn check(&mut self, manual: bool) {
        {
            let mut s = self.state.lock().unwrap();
            if matches!(*s, State::Checking { .. } | State::Downloading(_)) {
                return;
            }
            *s = State::Checking { manual };
        }
        self.next_check = unix_now() + CHECK_EVERY;
        let (slot, hwnd) = (self.state.clone(), self.hwnd);
        if crate::packaged::is() {
            let store = self.store.clone();
            crate::packaged::check(HWND(hwnd as *mut _), parse_version(VERSION).unwrap_or_default(), move |got| {
                let next = match got {
                    Ok(Some(up)) => {
                        let rel = Release { version: up.version.clone().unwrap_or_else(|| AFTER.into()), page: String::new(), installer: None, important: up.important };
                        *store.lock().unwrap() = Some(up);
                        State::Found { rel, manual }
                    }
                    Ok(None) => State::UpToDate { manual },
                    Err(why) => State::Failed { manual, why },
                };
                *slot.lock().unwrap() = next;
                wake(hwnd);
            });
            return;
        }
        std::thread::spawn(move || {
            let next = match fetch_latest() {
                Ok(rel) if is_newer(&rel.version, VERSION) => State::Found { rel, manual },
                Ok(_) => State::UpToDate { manual },
                Err(why) => State::Failed { manual, why },
            };
            *slot.lock().unwrap() = next;
            wake(hwnd);
        });
    }

    fn download(&mut self, rel: Release) {
        if rel.installer.is_none() {
            return;
        }
        *self.state.lock().unwrap() = State::Downloading(rel.clone());
        let (slot, hwnd) = (self.state.clone(), self.hwnd);
        std::thread::spawn(move || {
            *slot.lock().unwrap() = match download_installer(&rel) {
                Ok(p) => State::Ready(p.display().to_string()),
                Err(e) => State::DownloadFailed(rel, e),
            };
            wake(hwnd);
        });
    }

    /// Install the offered update: the Store does it, or its installer.
    fn install(&mut self, rel: Release, ctx: &mut Ctx) {
        if crate::packaged::is() {
            let store = self.store.lock().unwrap();
            let Some(up) = store.as_ref() else { return };
            *self.state.lock().unwrap() = State::Downloading(rel.clone());
            ctx.toast(Toast::new("update", "\u{E896}", col::GREEN, "Getting the update", format!("{} from the Microsoft Store", rel.name())).secs(10.0));
            let (slot, hwnd) = (self.state.clone(), self.hwnd);
            crate::packaged::install(HWND(hwnd as *mut _), up, move |how| {
                *slot.lock().unwrap() = State::Store(how);
                wake(hwnd);
            });
        } else if rel.installer.is_none() {
            self.open_page();
        } else {
            ctx.toast(Toast::new("update", "\u{E896}", col::GREEN, "Downloading update", rel.name()).secs(60.0));
            self.download(rel);
        }
    }

    /// Remember (or forget) the update that waits, for the dot in Settings.
    fn set_waiting(&self, ctx: &mut Ctx, version: Option<&str>) {
        if ctx.settings.extra.get(WAITING).map(String::as_str) == version {
            return;
        }
        match version {
            Some(v) => ctx.settings.extra.insert(WAITING.into(), v.into()),
            None => ctx.settings.extra.remove(WAITING),
        };
        ctx.settings.save();
    }

    fn open_page(&self) {
        if crate::packaged::is() {
            crate::app::open_later("ms-windows-store://downloadsandupdates");
            return;
        }
        crate::app::open_later(format!("https://github.com/{REPO}/releases/latest"));
    }
}

impl Module for Updater {
    fn tip(&self, id: u32) -> &'static str {
        match id {
            A_CHECK_NOW => "Look for a new version now",
            A_UPDATE => "Download and install the new version",
            A_LATER => "Not now: a dot in Settings keeps it in mind",
            A_SKIP => "Skip this version",
            A_OPEN_PAGE if crate::packaged::is() => "Open the Microsoft Store's updates",
            A_OPEN_PAGE => "See what's new on GitHub",
            _ => "",
        }
    }
    fn title(&self) -> &'static str {
        "Updates"
    }
    fn has_tab(&self) -> bool {
        false
    }

    fn tick(&mut self, ctx: &mut Ctx) {
        if crate::time::demo() {
            return;
        }
        // Automatic checks only when allowed (Settings > General, or the
        // installer's "Check for updates automatically" box).
        if ctx.settings.update_check && unix_now() >= self.next_check && unix_now() - self.started >= FIRST_CHECK_AFTER {
            self.check(false);
        }
        let state = self.state.lock().unwrap().clone();
        match state {
            State::Found { rel, manual } => {
                *self.state.lock().unwrap() = State::Idle;
                let skipped = rel.version == self.skip && !rel.important;
                self.set_waiting(ctx, (!skipped).then_some(rel.version.as_str()));
                let (seen, at) = {
                    let get = |k: &str| ctx.settings.extra.get(k).cloned().unwrap_or_default();
                    (get(SEEN), get(SEEN_AT).parse::<f64>().unwrap_or(0.0))
                };
                if offer_now(&rel, manual, &self.skip, &seen, unix_now() - at) {
                    ctx.settings.extra.insert(SEEN.into(), rel.version.clone());
                    ctx.settings.extra.insert(SEEN_AT.into(), format!("{:.0}", unix_now()));
                    ctx.settings.save();
                    let what = if rel.version == AFTER { format!("A newer Nookly is out (you have {VERSION})") } else { format!("{} is out (you have {VERSION})", rel.name()) };
                    let title = if rel.important { "Important update" } else { "Update available" };
                    let mut t = Toast::new("update", "\u{E895}", col::GREEN, title, what).secs(30.0);
                    t = if rel.installer.is_some() || crate::packaged::is() { t.action("Update", A_UPDATE) } else { t.action("Open page", A_OPEN_PAGE) };
                    t = t.action("Later", A_LATER);
                    ctx.toast(if rel.important { t } else { t.action("Skip", A_SKIP) });
                }
                // (Kept for the button in Settings too.)
                self.offer = Some(rel);
            }
            State::UpToDate { manual: true } => {
                *self.state.lock().unwrap() = State::Idle;
                self.set_waiting(ctx, None);
                ctx.toast(Toast::new("update", glyph::CHECK, col::GREEN, "You're up to date", format!("Nookly {VERSION} is the latest")));
            }
            State::Failed { manual, why } => {
                *self.state.lock().unwrap() = State::Idle;
                // Offline or GitHub busy: try again within the hour rather
                // than waiting half a day.
                self.next_check = self.next_check.min(unix_now() + RETRY_AFTER);
                if manual {
                    ctx.toast(Toast::new("update", "\u{E895}", col::YELLOW, "Couldn't check for updates", why));
                }
            }
            State::UpToDate { manual: false } => {
                *self.state.lock().unwrap() = State::Idle;
                self.set_waiting(ctx, None);
            }
            State::Store(how) => {
                *self.state.lock().unwrap() = State::Idle;
                // (Done: Windows closes this one. Canceled: the dot stays.)
                if let crate::packaged::Installed::Failed(why) = how {
                    ctx.toast(Toast::new("update", "\u{E895}", col::YELLOW, "Update failed", why).secs(10.0).action("Open Store", A_OPEN_PAGE));
                }
            }
            State::Ready(path) => {
                *self.state.lock().unwrap() = State::Idle;
                // Run the installer silently; it waits for us to exit (AppMutex),
                // upgrades in place and starts the new version.
                let file = HSTRING::from(path.as_str());
                crate::app::release_single_instance();
                let ok = unsafe {
                    ShellExecuteW(None, w!("open"), &file, w!("/SILENT /SUPPRESSMSGBOXES /NORESTART"), None, SW_SHOWNORMAL).0 as isize > 32
                };
                if ok {
                    unsafe {
                        let _ = DestroyWindow(ctx.hwnd);
                    }
                } else {
                    ctx.toast(Toast::new("update", "\u{E895}", col::YELLOW, "Couldn't start the installer", "Opening the download page instead"));
                    self.open_page();
                }
            }
            State::DownloadFailed(rel, why) => {
                *self.state.lock().unwrap() = State::Idle;
                self.offer = Some(rel);
                ctx.toast(Toast::new("update", "\u{E895}", col::YELLOW, "Update failed", why).action("Open page", A_OPEN_PAGE));
            }
            _ => {}
        }
    }

    fn action(&mut self, id: u32, _rel: Rel, ctx: &mut Ctx) {
        let offered = self.offer.clone();
        match id {
            A_CHECK_NOW => self.check(true),
            A_UPDATE | A_INSTALL => {
                let busy = matches!(*self.state.lock().unwrap(), State::Checking { .. } | State::Downloading(_));
                match offered {
                    Some(rel) if !busy => self.install(rel, ctx),
                    // Found before this start: look again, which offers it.
                    None if id == A_INSTALL => self.check(true),
                    _ => {}
                }
            }
            A_SKIP => {
                if let Some(rel) = offered {
                    self.skip = rel.version.clone();
                    ctx.settings.extra.insert("update_skip".into(), rel.version);
                    ctx.settings.extra.remove(WAITING);
                    ctx.settings.save();
                }
                self.offer = None;
            }
            // The dot in Settings stays, and its button still installs it.
            A_LATER => {}
            A_OPEN_PAGE => self.open_page(),
            _ => {}
        }
    }

    fn debug_state(&self) -> String {
        format!("version {VERSION}, skip='{}'", self.skip)
    }
}

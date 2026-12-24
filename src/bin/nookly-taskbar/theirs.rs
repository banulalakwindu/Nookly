//! The tray icons only Windows knows. Most apps add their icon again when a
//! taskbar starts (see tray.rs), but some never do: older apps, and ones
//! running as administrator, which the message can't reach. Windows still
//! has theirs, so ask it:
//!
//! - **What there is**: Windows keeps a note of every tray icon it has met
//!   (its app, number, name and picture, under NotifyIconSettings). For the
//!   apps running now, Windows says which of those icons it holds. Looked at
//!   once after the start and when the icons are opened, off the bar's thread.
//! - **Clicks**: Windows won't say what message the app wants, so its own
//!   (unseen) hidden-icons list does the clicking.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use nookly_core::shell;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

use crate::tray::{self, TrayIcon};

const NOTES: &str = r"Control Panel\NotifyIconSettings";
/// Windows 11's window for its hidden icons.
const LIST: PCWSTR = w!("TopLevelWindowForOverflowXamlIsland");
/// On that window while it's see-through because of us.
const UNSEEN: PCWSTR = w!("Nookly.Unseen");

static LOOKING: AtomicBool = AtomicBool::new(false);
static CLICKING: AtomicBool = AtomicBool::new(false);

/// Is Windows' taskbar (see-through) up for a click just now? It isn't to
/// be hidden again until that's done.
pub fn clicking() -> bool {
    CLICKING.load(Ordering::Relaxed)
}

/// An icon Windows has a note of.
struct Note {
    key: String,
    /// The app's file name, lower case.
    exe: String,
    id: u32,
    guid: Option<GUID>,
    tip: String,
}

fn value(key: &str, name: PCWSTR, kind: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
    let key = HSTRING::from(key);
    let mut n = 0u32;
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, &key, name, kind, None, None, Some(&mut n)).ok().ok()?;
        let mut b = vec![0u8; n as usize];
        RegGetValueW(HKEY_CURRENT_USER, &key, name, kind, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)).ok().ok()?;
        b.truncate(n as usize);
        Some(b)
    }
}

fn text(key: &str, name: PCWSTR) -> String {
    let b = value(key, name, RRF_RT_REG_SZ).unwrap_or_default();
    let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&w)
}

/// "{6D80...}\App\app.exe" -> "app.exe".
fn file_name(path: &str) -> String {
    path.rsplit('\\').next().unwrap_or("").to_lowercase()
}

/// "{D36B22A6-995E-4340-8339-3DE08C6840DF}".
fn guid(s: &str) -> Option<GUID> {
    let hex: String = s.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    (hex.len() == 32).then(|| u128::from_str_radix(&hex, 16).ok().map(GUID::from_u128)).flatten()
}

fn notes() -> Vec<Note> {
    let mut v = Vec::new();
    unsafe {
        let mut root = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(NOTES), Some(0), KEY_READ, &mut root) != ERROR_SUCCESS {
            return v;
        }
        for i in 0.. {
            let mut buf = [0u16; 128];
            let mut n = buf.len() as u32;
            if RegEnumKeyExW(root, i, Some(PWSTR(buf.as_mut_ptr())), &mut n, None, None, None, None) != ERROR_SUCCESS {
                break;
            }
            let key = format!("{NOTES}\\{}", String::from_utf16_lossy(&buf[..n as usize]));
            let exe = file_name(&text(&key, w!("ExecutablePath")));
            let guid = guid(&text(&key, w!("IconGuid")));
            let id = value(&key, w!("UID"), RRF_RT_REG_DWORD).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes);
            if !exe.is_empty() && (guid.is_some() || id.is_some()) {
                v.push(Note { tip: text(&key, w!("InitialTooltip")), key, exe, id: id.unwrap_or(0), guid });
            }
        }
        let _ = RegCloseKey(root);
    }
    v
}

/// The programs running: id -> file name, lower case. (Also those whose
/// path we may not read.)
fn programs() -> HashMap<u32, String> {
    let mut m = HashMap::new();
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return m };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        while more {
            let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(0);
            m.insert(e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase());
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    m
}

/// Every window that could own an icon, message-only ones too.
fn windows() -> Vec<HWND> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
        TRUE
    }
    let mut v: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut v as *mut _ as isize));
        let mut prev = None;
        while let Ok(h) = FindWindowExW(Some(HWND_MESSAGE), prev, PCWSTR::null(), PCWSTR::null()) {
            // (Windows closing meanwhile could send this round in circles.)
            if h.is_invalid() || v.len() > 20_000 {
                break;
            }
            v.push(h);
            prev = Some(h);
        }
    }
    v
}

/// Where Windows has an icon (its hidden-icons button while it's in the
/// closed list); None: Windows doesn't have it.
fn place(owner: isize, id: u32, guid: Option<GUID>) -> Option<RECT> {
    let n = NOTIFYICONIDENTIFIER { cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: HWND(owner as *mut _), uID: id, guidItem: guid.unwrap_or_default() };
    unsafe { Shell_NotifyIconGetRect(&n).ok() }
}

/// Look for icons Windows has and we don't, in the background; the bar
/// hears of them like of any other.
pub fn look() {
    if LOOKING.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(|| {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let found = found();
        tray::merge(found, |i| place(i.owner, i.id, i.guid).is_some());
        unsafe { CoUninitialize() };
        LOOKING.store(false, Ordering::Relaxed);
    });
}

fn found() -> Vec<TrayIcon> {
    let (notes, programs) = (notes(), programs());
    let mut v: Vec<TrayIcon> = Vec::new();
    let mut add = |n: &Note, owner: isize, pid: u32| {
        if tray::has(owner, n.id, n.guid) || v.iter().any(|i| i.owner == owner && i.id == n.id && i.guid == n.guid) || place(owner, n.id, n.guid).is_none() {
            return;
        }
        let icon = value(&n.key, w!("IconSnapshot"), RRF_RT_REG_BINARY).and_then(|b| picture(&b));
        let tip = if n.tip.trim().is_empty() { n.exe.trim_end_matches(".exe").to_string() } else { n.tip.trim().to_string() };
        v.push(TrayIcon { owner, id: n.id, guid: n.guid, callback: 0, version: 0, tip, hidden: false, icon, icon_ver: 0, pid, borrowed: true });
    };
    for n in notes.iter().filter(|n| n.guid.is_some()) {
        if let Some(pid) = programs.iter().find(|p| *p.1 == n.exe).map(|p| *p.0) {
            add(n, 0, pid);
        }
    }
    for h in windows() {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        let Some(exe) = programs.get(&pid) else { continue };
        for n in notes.iter().filter(|n| n.guid.is_none() && n.exe == *exe) {
            add(n, h.0 as isize, pid);
        }
    }
    v
}

/// A picture file's pixels (premultiplied BGRA, square).
fn picture(bytes: &[u8]) -> Option<(u32, Vec<u8>)> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let s = f.CreateStream().ok()?;
        s.InitializeFromMemory(bytes).ok()?;
        let frame = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
        let c = f.CreateFormatConverter().ok()?;
        c.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        c.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 || w > 512 || h > 512 {
            return None;
        }
        let mut px = vec![0u8; (w * h * 4) as usize];
        c.CopyPixels(std::ptr::null(), w * 4, &mut px).ok()?;
        Some(tray::square(w, h, px))
    }
}

/// Windows' hidden-icons list see-through, or as it was.
fn unseen(h: HWND, on: bool) {
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let layered = WS_EX_LAYERED.0 as isize;
        if on && ex & layered == 0 {
            let _ = SetPropW(h, UNSEEN, Some(HANDLE(1 as *mut _)));
            SetWindowLongPtrW(h, GWL_EXSTYLE, ex | layered);
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA);
        } else if !on && !GetPropW(h, UNSEEN).is_invalid() {
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
            SetWindowLongPtrW(h, GWL_EXSTYLE, ex & !layered);
            let _ = RemovePropW(h, UNSEEN);
        }
    }
}

fn list() -> Option<HWND> {
    unsafe { FindWindowW(LIST, PCWSTR::null()).ok().filter(|h| !h.is_invalid()) }
}

/// Put Windows' list back if we were ended in the middle of a click.
pub fn tidy() {
    if let Some(l) = list() {
        unseen(l, false);
    }
}

/// Click an icon through Windows' own hidden-icons list, unseen.
pub fn click(icon: &TrayIcon, right: bool) {
    if CLICKING.swap(true, Ordering::Relaxed) {
        return;
    }
    let icon = icon.clone();
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let r = through_windows(&icon, right);
        crate::dbg_log(&format!("tray click through Windows: {} right {right}: {r:?}", icon.tip));
        unsafe { CoUninitialize() };
        CLICKING.store(false, Ordering::Relaxed);
        crate::hide_windows_again();
    });
}

/// Try `f` every 30 ms until it gives something, for at most `ms`.
fn wait<T>(ms: u64, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + Duration::from_millis(ms);
    loop {
        if let Some(x) = f() {
            return Some(x);
        }
        if Instant::now() >= end {
            return None;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn through_windows(icon: &TrayIcon, right: bool) -> std::result::Result<(), &'static str> {
    unsafe {
        let bar = shell::tray().ok_or("no taskbar")?;
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(|_| "no automation")?;
        // (It's see-through already, but has to be up for its list to open;
        // auto-hidden as it is, it comes up when it's in front.)
        let before = GetForegroundWindow();
        let _ = ShowWindow(bar, SW_SHOWNA);
        // (Put in front at once, it stays away.)
        std::thread::sleep(Duration::from_millis(120));
        let _ = SetForegroundWindow(bar);
        let r = press_in(&uia, bar, icon, right);
        // Nothing of the app's came to the front: back to what was.
        let now = GetForegroundWindow();
        if (now == bar || Some(now) == list()) && IsWindow(Some(before)).as_bool() {
            let _ = SetForegroundWindow(before);
        }
        r
    }
}

fn press_in(uia: &IUIAutomation, bar: HWND, icon: &TrayIcon, right: bool) -> std::result::Result<(), &'static str> {
    unsafe {
        // (Told from Windows' own tray window: with ours in front of it, the
        // place is counted from ours.)
        let rect = || tray::step_aside(|| place(icon.owner, icon.id, icon.guid));
        // What Windows shows where it says the icon is: the icon itself, or
        // the button of the list it's in.
        let (el, in_list) = wait(1500, || at(uia, bar, rect()?)).ok_or("not on the taskbar")?;
        if !in_list {
            return press(&el, right);
        }
        let l = list().ok_or("no list")?;
        let had = crate::menus_of(icon.pid);
        unseen(l, true);
        let r = (|| {
            press(&el, false)?;
            wait(1500, || IsWindowVisible(l).as_bool().then_some(())).ok_or("the list didn't open")?;
            // (It slides open: once the icon has stopped moving, or the one
            // next to it would be hit.)
            let mut last = None;
            let (item, _) = wait(1500, || {
                let r = rect()?;
                if last.replace(r) != Some(r) {
                    return None;
                }
                at(uia, l, r).filter(|x| !x.1)
            }).ok_or("not in the list")?;
            press(&item, right)
        })();
        // It stays (unseen, clicks go through it) while the app's menu is
        // open: closing it would close the menu too.
        let mut quiet = Instant::now();
        let end = quiet + Duration::from_secs(120);
        while IsWindowVisible(l).as_bool() && Instant::now() < end && quiet.elapsed() < Duration::from_millis(1200) {
            if r.is_err() {
                break;
            }
            if menu_of(icon.pid, &had, &[bar, l]) {
                quiet = Instant::now();
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if IsWindowVisible(l).as_bool() {
            let front = GetForegroundWindow();
            let _ = press(&el, false);
            wait(1000, || (!IsWindowVisible(l).as_bool()).then_some(()));
            if front != bar && front != l {
                let _ = SetForegroundWindow(front);
            }
        }
        unseen(l, false);
        r
    }
}

/// Is a menu open for the clicked icon: Windows' kind, one the app draws
/// (it wasn't there before: `had`), or one that's in front?
fn menu_of(pid: u32, had: &[HWND], not: &[HWND]) -> bool {
    if crate::menu_showing() || crate::menus_of(pid).iter().any(|w| !had.contains(w)) {
        return true;
    }
    let front = unsafe { GetForegroundWindow() };
    let mut p = 0u32;
    unsafe { GetWindowThreadProcessId(front, Some(&mut p)) };
    !front.is_invalid() && !not.contains(&front) && !had.contains(&front) && p != std::process::id() && crate::menus_of(p).contains(&front)
}

/// The tray button of `window` at the middle of `r`, and whether it's the
/// one that opens the list (else it's an app's icon).
fn at(uia: &IUIAutomation, window: HWND, r: RECT) -> Option<(IUIAutomationElement, bool)> {
    unsafe {
        let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        let root = uia.ElementFromHandle(window).ok()?;
        for (id, opens) in [("NotifyItemIcon", false), ("SystemTrayIcon", true)] {
            let c = uia.CreatePropertyCondition(UIA_AutomationIdPropertyId, &windows::Win32::System::Variant::VARIANT::from(BSTR::from(id))).ok()?;
            let all = root.FindAll(TreeScope_Descendants, &c).ok()?;
            for k in 0..all.Length().unwrap_or(0) {
                let Ok(e) = all.GetElement(k) else { continue };
                if e.CurrentBoundingRectangle().is_ok_and(|b| x >= b.left && x < b.right && y >= b.top && y < b.bottom) {
                    return Some((e, opens));
                }
            }
        }
        None
    }
}

fn press(e: &IUIAutomationElement, right: bool) -> std::result::Result<(), &'static str> {
    unsafe {
        if right {
            return e.cast::<IUIAutomationElement3>().and_then(|e| e.ShowContextMenu()).map_err(|_| "no menu");
        }
        e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).and_then(|p| p.Invoke()).map_err(|_| "can't be clicked")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_windows_notes() {
        assert_eq!(file_name(r"{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}\Helakuru\Helakuru.exe"), "helakuru.exe");
        assert_eq!(guid("{D36B22A6-995E-4340-8339-3DE08C6840DF}"), Some(GUID::from_u128(0xD36B22A6_995E_4340_8339_3DE08C6840DF)));
        assert_eq!(guid(""), None);
    }
}

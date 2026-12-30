//! Shapes drawn by Windows' compositor, for the styles other than Notch (of
//! the taskbar) and the notch's own that float free of the edge: a
//! rounded body (solid, or live glass), its shadow and rim, and a picture of
//! its content that only this program paints. The springs run inside DWM, at
//! the screen's own rate, and nothing here runs while they do.
//!
//! A `Stage` is a click-through window that goes under one of the program's
//! own (that one takes the mouse). Everything is in the stage's pixels.
//!
//! `Effect`, `shadow_pixels` and the way the springs drive one property set
//! are adapted from the `smooth-compose` crate of github.com/fursonek/smooth,
//! copyright (c) 2026 Smooth contributors, used under the MIT licence
//! (LICENSE-smooth-MIT.txt beside this file).

use windows::Foundation::{IPropertyValue, IReference, PropertyValue, Size, TimeSpan};
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::Graphics::Effects::{IGraphicsEffect, IGraphicsEffect_Impl, IGraphicsEffectSource, IGraphicsEffectSource_Impl};
use windows::System::DispatcherQueueController;
use windows::UI::Color as UiColor;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::{CLSID_D2D1Saturation, ID2D1Factory, ID2D1Geometry, ID2D1PathGeometry};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::*;
use windows::Win32::System::WinRT::Graphics::Direct2D::*;
use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;
use windows_numerics::{Vector2, Vector3};

use crate::gfx::Color;

/// The class of the stages' windows (each program registers it for itself,
/// with `register`).
pub const CLASS: PCWSTR = w!("NooklyTaskbarStage");

/// Where to say what went wrong (the program's debug log).
pub static LOG: std::sync::OnceLock<fn(&str)> = std::sync::OnceLock::new();

fn note(s: &str) {
    if let Some(f) = LOG.get() {
        f(s);
    }
}

unsafe extern "system" fn plain_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// Before the first stage, in a program that hasn't registered the class.
pub fn register() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        RegisterClassExW(&WNDCLASSEXW { cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(plain_proc), hInstance: hinst.into(), lpszClassName: CLASS, ..Default::default() });
    });
}

/// A Direct2D effect the compositor should run, and its one number.
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Effect {
    id: GUID,
    value: f32,
    source: IGraphicsEffectSource,
}

impl IGraphicsEffect_Impl for Effect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::new())
    }
    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}
impl IGraphicsEffectSource_Impl for Effect_Impl {}
impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.id)
    }
    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        Err(E_INVALIDARG.into())
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(1)
    }
    fn GetProperty(&self, i: u32) -> Result<IPropertyValue> {
        if i == 0 { PropertyValue::CreateSingle(self.value)?.cast() } else { Err(E_INVALIDARG.into()) }
    }
    fn GetSource(&self, _: u32) -> Result<IGraphicsEffectSource> {
        Ok(self.source.clone())
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1)
    }
}

/// A shadow to stretch around the shape (nine parts): premultiplied BGRA.
/// `hollow`: none under the shape itself (it can be seen through).
fn shadow_pixels(n: u32, reach: f32, corner: f32, strength: f32, fall: f32, hollow: bool, c: Color) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half - reach;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (px, py) = ((x as f32 + 0.5 - half).abs(), (y as f32 + 0.5 - half).abs());
            let (qx, qy) = (px - edge + corner, py - edge + corner);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            let mut soft = (1.0 - (d / reach + 0.12).clamp(0.0, 1.0)).powf(fall) * strength;
            if hollow {
                soft *= (d + 0.5).clamp(0.0, 1.0);
            }
            out.extend([c.b, c.g, c.r, 1.0].map(|v| (v * soft.clamp(0.0, 1.0) * 255.0).round() as u8));
        }
    }
    out
}

fn ui(c: Color) -> UiColor {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    UiColor { A: b(c.a), R: b(c.r), G: b(c.g), B: b(c.b) }
}

fn white(a: f32) -> Color {
    crate::gfx::hex(0xFFFFFF).with_a(a)
}

fn single(v: f32) -> Result<IReference<f32>> {
    PropertyValue::CreateSingle(v)?.cast()
}

/// Tests and pictures: what's behind is made up, so no live glass.
pub static MADE_UP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Trying the bar out as if the compositor couldn't be had.
pub static PLAIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What all the stages share: one compositor and one painting device.
struct Shared {
    c: Compositor,
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    graphics: CompositionGraphicsDevice,
}

thread_local! {
    /// (None inside: it couldn't start, and isn't tried again.)
    static ONE: std::cell::RefCell<Option<Option<(Compositor, DispatcherQueueController)>>> = const { std::cell::RefCell::new(None) };
    static SHARED: std::cell::RefCell<Option<Option<std::rc::Rc<Shared>>>> = const { std::cell::RefCell::new(None) };
}

fn shared() -> Option<std::rc::Rc<Shared>> {
    if PLAIN.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    SHARED.with(|s| {
        s.borrow_mut()
            .get_or_insert_with(|| match make_shared() {
                Ok(s) => Some(std::rc::Rc::new(s)),
                Err(e) => {
                    note(&format!("no compositor: {e}"));
                    None
                }
            })
            .clone()
    })
}

/// The thread's compositor (stages and panes share it).
fn compositor() -> Result<Compositor> {
    let make = || -> Result<(Compositor, DispatcherQueueController)> {
        let queue = unsafe {
            CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_NONE,
            })?
        };
        Ok((Compositor::new()?, queue))
    };
    ONE.with(|o| {
        let mut o = o.borrow_mut();
        let got = o.get_or_insert_with(|| make().inspect_err(|e| note(&format!("no compositor: {e}"))).ok());
        got.as_ref().map(|x| x.0.clone()).ok_or(Error::empty())
    })
}

fn make_shared() -> Result<Shared> {
    unsafe {
        let c = compositor()?;
        let (mut d3d, mut ctx) = (None, None);
        // (Painted without the GPU: the pictures are small, and a device on
        // it costs megabytes.)
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d3d), None, Some(&mut ctx))?;
        let (device, ctx) = (d3d.ok_or(Error::empty())?, ctx.ok_or(Error::empty())?);
        let graphics = c.cast::<ICompositorInterop>()?.CreateGraphicsDevice(&device)?;
        Ok(Shared { c, device, ctx, graphics })
    }
}

/// Is what's behind a window to be had live? (Documented for Windows 11.)
pub fn live_glass() -> bool {
    build() >= 22000
}

/// Windows' build number (0: not known).
pub fn build() -> u32 {
    static BUILD: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *BUILD.get_or_init(|| {
        use windows::Win32::System::Registry::*;
        let mut b = [0u16; 16];
        let mut n = std::mem::size_of_val(&b) as u32;
        unsafe {
            let _ = RegGetValueW(HKEY_LOCAL_MACHINE, w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"), w!("CurrentBuildNumber"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n));
        }
        String::from_utf16_lossy(&b).trim_end_matches('\0').parse().unwrap_or(0)
    })
}

/// How the shapes look.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub radius: f32,
    /// The background (its alpha: how solid).
    pub fill: Color,
    pub glass: bool,
    /// Light glass (dark text on it).
    pub light: bool,
    /// Only the content.
    pub bare: bool,
    pub shadow: bool,
    /// The background reaches the screen's edges: a line on this side only
    /// (1 the top, -1 the bottom).
    pub line: i8,
    pub scale: f32,
}

/// Where a shape goes. It stands on `base` and reaches `h` down from it
/// (`up` 0), up (1) or half each way (0.5: it moves up and down on the
/// springs of the centre).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Goal {
    pub key: u32,
    pub x: f32,
    pub w: f32,
    pub h: f32,
    pub base: f32,
    pub up: f32,
    /// What stays put across as it grows: its middle (0), or a side (-1 the
    /// left one, 1 the right one).
    pub hold: f32,
    /// Only its content, no shape.
    pub plain: bool,
    /// Where its middle starts from when it's new (across, or down for
    /// `up` 0.5), if not where it goes.
    pub at: Option<f32>,
    /// What it grows out of when it's new (its width and height).
    pub from: (f32, f32),
    /// Only its body, under all the others: no content, no shadow.
    pub flat: bool,
    /// How far it's moved from its content's place on the picture: held by
    /// the mouse (it comes at once, over the others).
    pub shift: f32,
    /// Closing: its content goes, and the shape goes back to `from`.
    pub closing: bool,
}

/// (stiffness, damping ratio) of the centre, the width and the height.
pub type Springs = [(f32, f32); 3];

/// Across, for what the mouse holds: right behind it.
const HELD: (f32, f32) = (70.0, 1.0);

struct Blob {
    goal: Goal,
    props: CompositionPropertySet,
    root: ContainerVisual,
    /// The content: its picture is the stage's, moved to this shape's part.
    art: SpriteVisual,
    brush: CompositionSurfaceBrush,
    body: ContainerVisual,
    /// A soft light around it: its colour, and how bright it is.
    glow: Option<(Color, SpriteVisual, f32)>,
}

pub struct Stage {
    pub hwnd: HWND,
    s: std::rc::Rc<Shared>,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    look: Option<Look>,
    blobs: Vec<Blob>,
    /// The painted picture, its size, where it is on the stage, and a
    /// fingerprint of its pixels.
    art: Option<CompositionDrawingSurface>,
    art_size: (u32, u32),
    art_at: (f32, f32),
    art_key: u64,
    at: RECT,
    slide: f32,
    visible: bool,
    /// Content without a shape shows at once when it comes at its full size.
    pub settled: bool,
}

impl Drop for Stage {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

impl Stage {
    /// None when Windows' compositor can't be had.
    pub fn new() -> Option<Stage> {
        let s = shared()?;
        match Self::make(s) {
            Ok(s) => Some(s),
            Err(e) => {
                note(&format!("no stage: {e}"));
                None
            }
        }
    }

    fn make(s: std::rc::Rc<Shared>) -> Result<Stage> {
        unsafe {
            let hinst = GetModuleHandleW(None)?;
            let hwnd = CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASS,
                w!(""),
                WS_POPUP,
                0,
                0,
                10,
                10,
                None,
                None,
                Some(hinst.into()),
                None,
            )?;
            crate::shell::keep_in_peek(hwnd);
            let made = (|| {
                let target = s.c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd, true)?;
                let root = s.c.CreateContainerVisual()?;
                target.SetRoot(&root)?;
                Ok((target, root))
            })();
            let (target, root) = match made {
                Ok(x) => x,
                Err(e) => {
                    let _ = DestroyWindow(hwnd);
                    return Err(e);
                }
            };
            Ok(Stage {
                hwnd,
                s,
                _target: target,
                root,
                look: None,
                blobs: Vec::new(),
                art: None,
                art_size: (0, 0),
                art_at: (0.0, 0.0),
                art_key: 0,
                at: RECT::default(),
                slide: 0.0,
                visible: false,
                settled: false,
            })
        }
    }

    /// Put it here on the screen, right under `above`.
    pub fn place(&mut self, r: RECT, above: HWND) {
        unsafe {
            if r != self.at {
                self.at = r;
                let _ = self.root.SetSize(Vector2 { X: (r.right - r.left) as f32, Y: (r.bottom - r.top) as f32 });
            }
            let _ = SetWindowPos(self.hwnd, Some(above), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE);
        }
    }

    pub fn show(&mut self, on: bool) {
        if self.visible != on {
            self.visible = on;
            unsafe {
                let _ = ShowWindow(self.hwnd, if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
            }
            if !on {
                self.clear();
            }
        }
    }

    pub fn clear(&mut self) {
        for b in self.blobs.drain(..) {
            let _ = self.root.Children().and_then(|c| c.Remove(&b.root));
        }
    }

    /// The content's picture (premultiplied BGRA) and where its top left is.
    /// The same picture again costs nothing.
    pub fn paint(&mut self, w: u32, h: u32, px: &[u8], at: (f32, f32)) -> Result<()> {
        // (Eight bytes at a time: this runs for every repaint.)
        let key = px.chunks_exact(8).fold(0xcbf2_9ce4_8422_2325u64 ^ ((w as u64) << 32 | h as u64), |k, b| {
            (k ^ u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])).wrapping_mul(0x100_0000_01b3).rotate_left(23)
        });
        let new = self.art.is_none() || self.art_size != (w, h);
        if new {
            let size = Size { Width: w as f32, Height: h as f32 };
            self.art = Some(self.s.graphics.CreateDrawingSurface(size, DirectXPixelFormat::B8G8R8A8UIntNormalized, DirectXAlphaMode::Premultiplied)?);
            self.art_size = (w, h);
        }
        let Some(art) = self.art.as_ref() else { return Ok(()) };
        if new || key != self.art_key {
            fill(art, &self.s.ctx, w, h, px)?;
            self.art_key = key;
        }
        if new {
            for b in &self.blobs {
                b.brush.SetSurface(art)?;
            }
        }
        if new || at != self.art_at {
            self.art_at = at;
            for b in &self.blobs {
                aim_art(b, at)?;
            }
        }
        Ok(())
    }

    /// Send the shapes where they should be, on their springs (`still`: at
    /// once). New ones grow, ones no longer there go.
    pub fn go(&mut self, look: Look, goals: &[Goal], springs: &Springs, still: bool) -> Result<()> {
        if self.look != Some(look) {
            // (Another look: made again where they are.)
            if look.glass {
                let on = BOOL(1);
                unsafe {
                    let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as *const _, 4);
                }
            }
            self.clear();
            self.look = Some(look);
            for g in goals.iter().filter(|g| !g.closing) {
                let b = self.blob(&look, Goal { from: (g.w, g.h), at: None, ..*g })?;
                self.blobs.push(b);
            }
        }
        let mut k = 0;
        while k < self.blobs.len() {
            // (One that stands another way now is made again.)
            let b = self.blobs[k].goal;
            if goals.iter().any(|g| g.key == b.key && (g.closing || g.hold == b.hold && g.plain == b.plain && (g.up == 0.5) == (b.up == 0.5))) {
                k += 1;
            } else {
                let b = self.blobs.remove(k);
                self.root.Children()?.Remove(&b.root)?;
            }
        }
        for g in goals {
            let i = match self.blobs.iter().position(|b| b.goal.key == g.key) {
                Some(i) => i,
                None if g.closing => continue,
                None => {
                    let b = self.blob(&look, *g)?;
                    self.blobs.push(b);
                    self.blobs.len() - 1
                }
            };
            let was = self.blobs[i].goal;
            let fresh = was.x.is_nan();
            if (Goal { from: g.from, at: g.at, ..was }) == *g && was.closing == g.closing && !(g.closing && was.from != g.from) {
                continue;
            }
            self.blobs[i].goal = *g;
            let b = &self.blobs[i];
            let held_now = g.shift != 0.0;
            if held_now && was.shift == 0.0 {
                self.root.Children()?.Remove(&b.root)?;
                self.root.Children()?.InsertAtTop(&b.root)?;
            }
            let (w, h) = if g.closing { g.from } else { (g.w, g.h) };
            // (Up and down too, where that's the way the shapes stand.)
            let down = g.up == 0.5;
            for (name, v, s) in [(h!("x"), held(g), if held_now { HELD } else { springs[0] }), (h!("w"), w, springs[1]), (h!("h"), h, springs[2]), (h!("b"), g.base, if held_now { HELD } else { springs[0] })].into_iter().take(if down { 4 } else { 3 }) {
                if still {
                    b.props.StopAnimation(name)?;
                    b.props.InsertScalar(name, v)?;
                    continue;
                }
                let a = self.s.c.CreateSpringScalarAnimation()?;
                a.SetDampingRatio(s.1)?;
                // (The "period" is the inverse of the angular frequency.)
                a.SetPeriod(TimeSpan { Duration: (1e7 / s.0) as i64 })?;
                a.SetFinalValue(&single(v)?)?;
                b.props.StartAnimation(name, &a)?;
            }
            if !down {
                b.props.InsertScalar(h!("b"), g.base)?;
            }
            b.props.InsertScalar(h!("u"), g.up)?;
            if g.closing {
                self.fade(&b.props, 0.0, if still { 1 } else { 90 })?;
            } else {
                b.props.InsertScalar(h!("tw"), g.w)?;
                b.props.InsertScalar(h!("th"), g.h)?;
                b.art.SetSize(Vector2 { X: g.w, Y: g.h })?;
                aim_art(b, self.art_at)?;
                if was.closing || fresh {
                    // (Without a shape around it, it can't come with that.)
                    // (One that's new at its full size was there all along.)
                    let slow = g.plain && !still && !(self.settled && g.from == (g.w, g.h));
                    self.fade_after(&b.props, 1.0, if slow { 160 } else { 1 }, if slow { 150 } else { 0 })?;
                }
            }
        }
        Ok(())
    }

    fn fade(&self, props: &CompositionPropertySet, to: f32, ms: i64) -> Result<()> {
        self.fade_after(props, to, ms, 0)
    }

    fn fade_after(&self, props: &CompositionPropertySet, to: f32, ms: i64, wait: i64) -> Result<()> {
        let a = self.s.c.CreateScalarKeyFrameAnimation()?;
        a.SetDelayTime(TimeSpan { Duration: wait * 10_000 })?;
        a.InsertKeyFrame(1.0, to)?;
        a.SetDuration(TimeSpan { Duration: ms * 10_000 })?;
        props.StartAnimation(h!("a"), &a)
    }

    /// The shapes go by other keys from now on.
    pub fn rekey(&mut self, f: &dyn Fn(u32) -> u32) {
        for b in self.blobs.iter_mut() {
            b.goal.key = f(b.goal.key);
        }
    }

    /// Two shapes trade places: each goes on as the other, from where it is
    /// (`b` over the rest). `still`: they fade in where they go instead.
    pub fn swap(&mut self, a: u32, b: u32, still: bool) -> Result<()> {
        for k in self.blobs.iter_mut() {
            k.goal.key = if k.goal.key == a { b } else if k.goal.key == b { a } else { continue };
            if k.goal.key == b {
                self.root.Children()?.Remove(&k.root)?;
                self.root.Children()?.InsertAtTop(&k.root)?;
            }
            if still {
                let f = self.s.c.CreateScalarKeyFrameAnimation()?;
                f.InsertKeyFrame(0.0, 0.0)?;
                f.InsertKeyFrame(1.0, 1.0)?;
                f.SetDuration(TimeSpan { Duration: 1_800_000 })?;
                k.root.StartAnimation(h!("Opacity"), &f)?;
            }
        }
        Ok(())
    }

    /// Light around this shape, this bright (0 to 1), and around no other.
    /// Only a change costs anything.
    pub fn glow(&mut self, on: Option<(u32, Color, f32)>) -> Result<()> {
        let Some(look) = self.look else { return Ok(()) };
        for i in 0..self.blobs.len() {
            let want = on.filter(|o| o.0 == self.blobs[i].goal.key);
            let b = &self.blobs[i];
            let (to, ms) = match (want, &b.glow) {
                (None, None) => continue,
                (None, Some(g)) if g.2 < 0.0 => continue,
                (None, Some(_)) => {
                    // (Back over the others: it can be the one that opens.)
                    self.root.Children()?.Remove(&b.root)?;
                    self.root.Children()?.InsertAtTop(&b.root)?;
                    (-1.0, 200)
                }
                (Some((_, c, level)), g) => {
                    if g.as_ref().is_none_or(|g| g.0 != c) {
                        let v = self.light(b, &look, c)?;
                        if let Some(old) = &g {
                            b.root.Children()?.Remove(&old.1)?;
                        }
                        self.blobs[i].glow = Some((c, v, -1.0));
                    }
                    let was = self.blobs[i].glow.as_ref().map_or(-1.0, |g| g.2);
                    if (was - level).abs() < 0.01 {
                        continue;
                    }
                    if was < 0.0 {
                        // Under the others: it only falls between them.
                        let r = &self.blobs[i].root;
                        self.root.Children()?.Remove(r)?;
                        self.root.Children()?.InsertAtBottom(r)?;
                    }
                    (level, if was < 0.0 { 300 } else { 70 })
                }
            };
            if let Some(g) = &mut self.blobs[i].glow {
                g.2 = to;
            }
            let a = self.s.c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrame(1.0, to)?;
            a.SetDuration(TimeSpan { Duration: ms * 10_000 })?;
            self.blobs[i].props.StartAnimation(h!("l"), &a)?;
        }
        Ok(())
    }

    /// The light itself: between the shape's shadow and its body.
    fn light(&self, b: &Blob, l: &Look, col: Color) -> Result<SpriteVisual> {
        let c = &self.s.c;
        // (As round as the shape is where it rests.)
        let (reach, corner) = ((26.0 * l.scale).round(), (l.radius.min(b.goal.w.min(b.goal.h) / 2.0).round() - 1.0).max(2.0));
        let inset = reach + corner;
        let n = inset as u32 * 2 + 2;
        let px = shadow_pixels(n, reach, corner, 1.0, 1.7, l.glass || l.fill.a < 0.99, col);
        let pic = self.s.graphics.CreateDrawingSurface(Size { Width: n as f32, Height: n as f32 }, DirectXPixelFormat::B8G8R8A8UIntNormalized, DirectXAlphaMode::Premultiplied)?;
        fill(&pic, &self.s.ctx, n, n, &px)?;
        let nine = c.CreateNineGridBrush()?;
        nine.SetInsets(inset)?;
        let whole = c.CreateSurfaceBrushWithSurface(&pic)?;
        whole.SetStretch(CompositionStretch::Fill)?;
        nine.SetSource(&whole)?;
        let v = c.CreateSpriteVisual()?;
        v.SetBrush(&nine)?;
        for (name, e) in [
            (h!("Offset"), format!("Vector3(g.x - Max(g.w, 0) * {} - {reach}, g.b - g.u * Max(g.h, 0) - {reach}, 0)", (b.goal.hold + 1.0) / 2.0)),
            (h!("Size"), format!("Vector2(Max(g.w, 0) + {r}, Max(g.h, 0) + {r})", r = reach * 2.0)),
            (h!("Opacity"), format!("Clamp((Min(g.w, g.h) - {}) / 2, 0, 1) * Clamp(0.5 + 0.5 * g.l, 0, 1)", corner * 2.0)),
        ] {
            let a = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
            a.SetReferenceParameter(h!("g"), &b.props)?;
            v.StartAnimation(name, &a)?;
        }
        b.root.Children()?.InsertBelow(&v, &b.body)?;
        Ok(v)
    }

    /// Move everything this far down (off the screen's edge, or back).
    /// (`side`: across instead.)
    pub fn slide(&mut self, y: f32, spring: (f32, f32), still: bool, side: bool) -> Result<()> {
        let name = if side { h!("Offset.X") } else { h!("Offset.Y") };
        if y == self.slide {
            return Ok(());
        }
        self.slide = y;
        if still {
            self.root.StopAnimation(name)?;
            return self.root.SetOffset(if side { Vector3 { X: y, Y: 0.0, Z: 0.0 } } else { Vector3 { X: 0.0, Y: y, Z: 0.0 } });
        }
        let a = self.s.c.CreateSpringScalarAnimation()?;
        a.SetDampingRatio(spring.1)?;
        a.SetPeriod(TimeSpan { Duration: (1e7 / spring.0) as i64 })?;
        a.SetFinalValue(&single(y)?)?;
        self.root.StartAnimation(name, &a)
    }

    /// Give back what painting holds (what's shown stays with DWM).
    pub fn trim(&self) {
        unsafe {
            self.s.ctx.ClearState();
            self.s.ctx.Flush();
            if let Ok(d) = self.s.device.cast::<windows::Win32::Graphics::Dxgi::IDXGIDevice3>() {
                d.Trim();
            }
        }
    }

    /// A shape's visuals. One set of numbers says where it is (centre,
    /// width, height, base); all the rest follows them.
    fn blob(&self, l: &Look, g: Goal) -> Result<Blob> {
        let c = &self.s.c;
        let props = c.CreatePropertySet()?;
        for (name, v) in [
            (h!("x"), g.at.filter(|_| g.up != 0.5).unwrap_or(held(&g))),
            (h!("w"), g.from.0),
            (h!("h"), g.from.1),
            (h!("b"), g.at.filter(|_| g.up == 0.5).unwrap_or(g.base)),
            (h!("u"), g.up),
            (h!("a"), if g.plain { 0.0 } else { 1.0 }),
            (h!("tw"), g.w),
            (h!("th"), g.h),
            (h!("l"), -1.0),
        ] {
            props.InsertScalar(name, v)?;
        }
        let expr = |e: String| -> Result<ExpressionAnimation> {
            let a = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
            a.SetReferenceParameter(h!("g"), &props)?;
            Ok(a)
        };
        let whole = Vector2 { X: 1.0, Y: 1.0 };
        // (The part of its width left of what stays put.)
        let part = (g.hold + 1.0) / 2.0;
        let x_of = |w: &str| if part == 0.5 { format!("(g.x - {w} / 2)") } else { format!("(g.x - {w} * {part})") };
        #[allow(non_snake_case)]
        let X = x_of("Max(g.w, 0)");
        const Y: &str = "(g.b - g.u * Max(g.h, 0))";
        const W: &str = "Max(g.w, 0)";
        const H: &str = "Max(g.h, 0)";
        // It has no size of its own: nothing in it is cut to one.
        let root = c.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(whole)?;
        let k = l.scale;
        let bare = l.bare || g.plain;

        if l.shadow && !bare && !g.flat {
            // (A little less round than the shape: with nothing left between
            // its corners DWM doesn't take the picture apart.)
            let (reach, corner) = ((14.0 * k).round(), (l.radius.round() - 1.0).max(2.0));
            let inset = reach + corner;
            // (None seen through the shape: it has to line up.)
            let see = l.glass || l.fill.a < 0.99;
            let down = if see { 0.0 } else { k.round() };
            let n = inset as u32 * 2 + 2;
            let px = shadow_pixels(n, reach, corner, if l.glass && l.light { 0.30 } else { 0.55 }, 3.0, see, crate::gfx::hex(0));
            let pic = self.s.graphics.CreateDrawingSurface(Size { Width: n as f32, Height: n as f32 }, DirectXPixelFormat::B8G8R8A8UIntNormalized, DirectXAlphaMode::Premultiplied)?;
            fill(&pic, &self.s.ctx, n, n, &px)?;
            let nine = c.CreateNineGridBrush()?;
            nine.SetInsets(inset)?;
            let whole_pic = c.CreateSurfaceBrushWithSurface(&pic)?;
            whole_pic.SetStretch(CompositionStretch::Fill)?;
            nine.SetSource(&whole_pic)?;
            let v = c.CreateSpriteVisual()?;
            v.SetBrush(&nine)?;
            v.StartAnimation(h!("Offset"), &expr(format!("Vector3({X} - {reach}, {Y} - {reach} + {down}, 0)"))?)?;
            v.StartAnimation(h!("Size"), &expr(format!("Vector2({W} + {r}, {H} + {r})", r = reach * 2.0))?)?;
            // (While it's smaller than its corners the parts would overlap.)
            v.StartAnimation(h!("Opacity"), &expr(format!("Clamp((Min(g.w, g.h) - {}) / 4, 0, 1)", corner * 2.0))?)?;
            root.Children()?.InsertAtTop(&v)?;
        }

        // The body, cut to the rounded shape.
        let body = c.CreateContainerVisual()?;
        body.SetRelativeSizeAdjustment(whole)?;
        root.Children()?.InsertAtTop(&body)?;
        let fade = |stops: &[(f32, Color)]| -> Result<CompositionBrush> {
            let b = c.CreateLinearGradientBrush()?;
            b.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
            b.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
            for (t, col) in stops {
                b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(*t, ui(*col))?)?;
            }
            b.cast()
        };
        let round = |inset: f32| -> Result<CompositionRoundedRectangleGeometry> {
            let geo = c.CreateRoundedRectangleGeometry()?;
            let r = (l.radius - inset).max(0.0);
            geo.StartAnimation(h!("CornerRadius"), &expr(format!("Vector2(Min({r}, Max(Min(g.w, g.h) / 2 - {inset}, 0)), Min({r}, Max(Min(g.w, g.h) / 2 - {inset}, 0)))"))?)?;
            geo.StartAnimation(h!("Offset"), &expr(format!("Vector2({X} + {inset}, {Y} + {inset})"))?)?;
            geo.StartAnimation(h!("Size"), &expr(format!("Vector2(Max({W} - {i}, 0), Max({H} - {i}, 0))", i = inset * 2.0))?)?;
            Ok(geo)
        };
        if !bare {
            body.SetClip(&c.CreateGeometricClipWithGeometry(&round(0.0)?)?)?;
            let layer = |brush: &CompositionBrush| -> Result<()> {
                let v = c.CreateSpriteVisual()?;
                v.SetBrush(brush)?;
                v.StartAnimation(h!("Offset"), &expr(format!("Vector3({X}, {Y}, 0)"))?)?;
                v.StartAnimation(h!("Size"), &expr(format!("Vector2({W}, {H})"))?)?;
                body.Children()?.InsertAtTop(&v)
            };
            if l.glass {
                // What's behind the window, blurred by DWM and always live.
                layer(&behind_brush(c)?)?;
            }
            layer(&c.CreateColorBrushWithColor(ui(l.fill))?.cast()?)?;
            if l.glass {
                let up = if l.light { 0.22 } else { 0.10 };
                layer(&fade(&[(0.0, white(up)), (0.45, white(0.0)), (1.0, white(0.04))])?)?;
            }
        }

        let art = c.CreateSpriteVisual()?;
        art.SetSize(Vector2 { X: g.w, Y: g.h })?;
        let brush = c.CreateSurfaceBrush()?;
        brush.SetStretch(CompositionStretch::None)?;
        brush.SetHorizontalAlignmentRatio(0.0)?;
        brush.SetVerticalAlignmentRatio(0.0)?;
        if let Some(s) = &self.art {
            brush.SetSurface(s)?;
        }
        art.SetBrush(&brush)?;
        // It stands still on the base; the shape only uncovers it.
        art.StartAnimation(h!("Offset"), &expr(format!("Vector3({}, g.b - g.u * g.th, 0)", x_of("g.tw")))?)?;
        art.StartAnimation(h!("Opacity"), &expr("g.a * Pow(Clamp(g.h / Max(g.th, 1), 0, 1) * Clamp(1 - Abs(g.w - g.tw) / Max(g.tw * 0.5, 1), 0, 1), 2)".into())?)?;
        if !g.flat {
            body.Children()?.InsertAtTop(&art)?;
        }

        if !bare && l.line != 0 {
            // Only the side toward the windows.
            let v = c.CreateSpriteVisual()?;
            let t = k.round().max(1.0);
            let c0 = if l.glass { white(if l.light { 0.55 } else { 0.28 }) } else { white(0.10) };
            v.SetBrush(&c.CreateColorBrushWithColor(ui(c0))?)?;
            let (x, y, w, h) = match l.line {
                2 => (X.to_string(), Y.to_string(), t.to_string(), H.to_string()),
                -2 => (format!("{X} + {W} - {t}"), Y.to_string(), t.to_string(), H.to_string()),
                1 => (X.to_string(), Y.to_string(), W.to_string(), t.to_string()),
                _ => (X.to_string(), format!("{Y} + {H} - {t}"), W.to_string(), t.to_string()),
            };
            v.StartAnimation(h!("Offset"), &expr(format!("Vector3({x}, {y}, 0)"))?)?;
            v.StartAnimation(h!("Size"), &expr(format!("Vector2({w}, {h})"))?)?;
            body.Children()?.InsertAtTop(&v)?;
        } else if !bare {
            // The rim: a line of light along the edge (a faint one when solid,
            // so a dark shape stands out on a dark desktop).
            let t = (if l.glass { 1.2 } else { 1.0 } * k).max(1.0);
            let shape = c.CreateSpriteShapeWithGeometry(&round(t / 2.0)?)?;
            shape.SetStrokeThickness(t)?;
            let stops = match (l.glass, l.light) {
                (true, true) => [0.85, 0.35, 0.60],
                (true, false) => [0.50, 0.14, 0.30],
                _ => [0.13, 0.07, 0.07],
            };
            shape.SetStrokeBrush(&fade(&[(0.0, white(stops[0])), (0.5, white(stops[1])), (1.0, white(stops[2]))])?)?;
            let rim = c.CreateShapeVisual()?;
            rim.SetRelativeSizeAdjustment(whole)?;
            rim.Shapes()?.Append(&shape)?;
            rim.StartAnimation(h!("Opacity"), &expr(format!("Clamp(Min(g.w, g.h) / {}, 0, 1)", 8.0 * k))?)?;
            root.Children()?.InsertAtTop(&rim)?;
        }
        if g.flat { self.root.Children()?.InsertAtBottom(&root)? } else { self.root.Children()?.InsertAtTop(&root)? }
        // (Not on its way yet: `go` sends it.)
        Ok(Blob { goal: Goal { x: f32::NAN, ..g }, props, root, art, brush, body, glow: None })
    }
}

/// What's behind a window, blurred by DWM and always live, a little more
/// colourful.
fn behind_brush(c: &Compositor) -> Result<CompositionBrush> {
    let src = CompositionEffectSourceParameter::Create(h!("behind"))?;
    let fx: IGraphicsEffect = Effect { id: CLSID_D2D1Saturation, value: 1.35, source: src.cast()? }.into();
    let b = c.CreateEffectFactory(&fx)?.CreateBrush()?;
    b.SetSourceParameter(h!("behind"), &c.CreateHostBackdropBrush()?)?;
    b.cast()
}

/// A Direct2D shape for the compositor to cut with.
#[implement(windows::Graphics::IGeometrySource2D, IGeometrySource2DInterop)]
struct Outline(ID2D1Geometry);
impl windows::Graphics::IGeometrySource2D_Impl for Outline_Impl {}
impl IGeometrySource2DInterop_Impl for Outline_Impl {
    fn GetGeometry(&self) -> Result<ID2D1Geometry> {
        Ok(self.0.clone())
    }
    fn TryGetGeometryUsingFactory(&self, _: Ref<ID2D1Factory>) -> Result<ID2D1Geometry> {
        Err(E_NOTIMPL.into())
    }
}

/// Live glass for a window that draws its shape itself: a click-through
/// window right under it that shows what's behind the two, blurred, inside
/// that shape. Nothing has to be grabbed off the screen, so no window ever
/// has to be left out of captures. It goes wherever its window goes.
///
/// A new shape is sent off only when the thread it was made on comes back to
/// its messages. For the glass to be there with the picture on top of it,
/// not a frame later, the panes live on a small thread of their own.
pub struct Pane {
    hwnd: HWND,
    over: HWND,
    key: [i32; 9],
}

/// What the panes' thread keeps of one.
struct Held {
    c: Compositor,
    _target: DesktopWindowTarget,
    glass: SpriteVisual,
}

thread_local! {
    static PANES: std::cell::RefCell<std::collections::HashMap<isize, Held>> = std::cell::RefCell::default();
}

/// For handing something to the panes' thread, while this one waits.
struct Hand<T>(T);
// Safe: Direct2D's factory is made for more than one thread (gfx.rs), and
// the rest are window handles.
unsafe impl<T> Send for Hand<T> {}
impl<T> Hand<T> {
    fn take(self) -> T {
        self.0
    }
}

type Job = Box<dyn FnOnce() + Send>;

struct PaneThread {
    id: u32,
    jobs: std::sync::mpsc::Sender<Job>,
}

/// The panes' thread; started with the first one. None: it can't be.
fn pane_thread() -> Option<&'static PaneThread> {
    static THREAD: std::sync::OnceLock<Option<PaneThread>> = std::sync::OnceLock::new();
    THREAD
        .get_or_init(|| {
            let (jobs, todo) = std::sync::mpsc::channel::<Job>();
            let (tell, told) = std::sync::mpsc::channel();
            let run = move || unsafe {
                use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let mut m = MSG::default();
                // (So that it has a message queue before anyone posts to it.)
                let _ = PeekMessageW(&mut m, None, WM_USER, WM_USER, PM_NOREMOVE);
                let ok = compositor().is_ok();
                let _ = tell.send(ok.then(|| windows::Win32::System::Threading::GetCurrentThreadId()));
                while ok && GetMessageW(&mut m, None, 0, 0).0 > 0 {
                    if m.hwnd.is_invalid() && m.message == WM_APP {
                        while let Ok(job) = todo.try_recv() {
                            job();
                        }
                    } else {
                        DispatchMessageW(&m);
                    }
                }
            };
            std::thread::Builder::new().name("glass".into()).stack_size(256 * 1024).spawn(run).ok()?;
            told.recv().ok().flatten().map(|id| PaneThread { id, jobs })
        })
        .as_ref()
}

/// Have the panes' thread do something, and wait for it (not forever).
fn on_pane_thread<T: 'static>(job: impl FnOnce() -> T + 'static) -> Option<T> {
    let th = pane_thread()?;
    let (tell, told) = std::sync::mpsc::channel();
    let job = Hand((job, tell));
    let job: Job = Box::new(move || {
        let (job, tell) = job.take();
        let _ = tell.send(Hand(job()));
    });
    th.jobs.send(job).ok()?;
    // Safe: only wakes the thread up.
    unsafe { PostThreadMessageW(th.id, WM_APP, WPARAM(0), LPARAM(0)).ok()? };
    told.recv_timeout(std::time::Duration::from_millis(500)).ok().map(|h| h.take())
}

/// (Its window's user data: there's a shape to show.)
unsafe fn follow(over: HWND, pane: HWND) {
    unsafe {
        let on = GetWindowLongPtrW(pane, GWLP_USERDATA) != 0 && IsWindowVisible(over).as_bool() && !IsIconic(over).as_bool();
        let mut r = RECT::default();
        let _ = GetWindowRect(over, &mut r);
        if !on {
            if IsWindowVisible(pane).as_bool() {
                let _ = ShowWindow(pane, SW_HIDE);
            }
            return;
        }
        let mut at = RECT::default();
        let _ = GetWindowRect(pane, &mut at);
        if at != r || !IsWindowVisible(pane).as_bool() || GetWindow(over, GW_HWNDNEXT).ok() != Some(pane) {
            let _ = SetWindowPos(pane, Some(over), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER);
        }
    }
}

unsafe extern "system" fn over_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, pane: usize) -> LRESULT {
    unsafe {
        let r = windows::Win32::UI::Shell::DefSubclassProc(h, m, w, l);
        if m == WM_WINDOWPOSCHANGED {
            follow(h, HWND(pane as *mut _));
        }
        r
    }
}

const PANE_ID: usize = 0x4e4b;

impl Drop for Pane {
    fn drop(&mut self) {
        // Safe: our own window, and our own subclass of the other.
        unsafe {
            let _ = windows::Win32::UI::Shell::RemoveWindowSubclass(self.over, Some(over_proc), PANE_ID);
        }
        let h = self.hwnd;
        on_pane_thread(move || unsafe {
            PANES.with(|p| p.borrow_mut().remove(&(h.0 as isize)));
            let _ = DestroyWindow(h);
        });
    }
}

impl Pane {
    /// Can there be one? (Not in tests, whose pictures have a made-up
    /// background, and not before Windows 11.)
    pub fn possible() -> bool {
        use std::sync::atomic::Ordering::Relaxed;
        live_glass() && !PLAIN.load(Relaxed) && !MADE_UP.load(Relaxed) && pane_thread().is_some()
    }

    pub fn new(over: HWND) -> Option<Pane> {
        register();
        let hwnd = on_pane_thread(|| Self::make().inspect_err(|e| note(&format!("no pane: {e}"))).ok())??;
        let p = Pane { hwnd, over, key: [i32::MIN; 9] };
        // Safe: the pane is taken off again before it goes.
        let ok = unsafe { windows::Win32::UI::Shell::SetWindowSubclass(over, Some(over_proc), PANE_ID, hwnd.0 as usize) };
        ok.as_bool().then_some(p)
    }

    /// (On the panes' thread.)
    fn make() -> Result<HWND> {
        let c = compositor()?;
        unsafe {
            let hinst = GetModuleHandleW(None)?;
            let hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, CLASS, w!(""), WS_POPUP, 0, 0, 10, 10, None, None, Some(hinst.into()), None)?;
            crate::shell::keep_in_peek(hwnd);
            let on = BOOL(1);
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as *const _, 4);
            let made = (|| {
                let target = c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd, true)?;
                let glass = c.CreateSpriteVisual()?;
                glass.SetBrush(&behind_brush(&c)?)?;
                target.SetRoot(&glass)?;
                Ok((target, glass))
            })();
            match made {
                Ok((target, glass)) => {
                    PANES.with(|p| p.borrow_mut().insert(hwnd.0 as isize, Held { c, _target: target, glass }));
                    Ok(hwnd)
                }
                Err(e) => {
                    let _ = DestroyWindow(hwnd);
                    Err(e)
                }
            }
        }
    }

    pub fn is_over(&self, h: HWND) -> bool {
        self.over == h
    }

    /// The shape to show (in its window's units, `scale` pixels each), down
    /// to `base`; None: nothing. `key` tells one shape from another.
    pub fn show(&mut self, shape: Option<(&ID2D1PathGeometry, f32, f32)>, key: [i32; 9]) {
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, shape.is_some() as isize);
        }
        if let Some((geo, scale, base)) = shape {
            if key != self.key {
                let (h, geo) = (self.hwnd.0 as isize, geo.clone());
                let done = on_pane_thread(move || {
                    PANES.with(|p| {
                        let p = p.borrow();
                        let Some(p) = p.get(&h) else { return };
                        if let Err(e) = p.cut(&geo, scale, base) {
                            note(&format!("the pane's shape: {e}"));
                        }
                    })
                });
                if done.is_some() {
                    self.key = key;
                }
            }
        }
        unsafe { follow(self.over, self.hwnd) }
    }
}

impl Held {
    fn cut(&self, geo: &ID2D1PathGeometry, scale: f32, base: f32) -> Result<()> {
        let source: windows::Graphics::IGeometrySource2D = Outline(geo.cast()?).into();
        let clip = self.c.CreateGeometricClipWithGeometry(&self.c.CreatePathGeometryWithPath(&CompositionPath::Create(&source)?)?)?;
        clip.SetScale(Vector2 { X: scale, Y: scale })?;
        self.glass.SetClip(&clip)?;
        self.glass.SetSize(Vector2 { X: 16384.0, Y: (base * scale).clamp(0.0, 16384.0) })?;
        // Sent off now, which takes a turn of this thread's messages, so
        // that it's on its way before the picture on top is. (Not waited for
        // until it shows: that takes a frame, and the picture would come
        // one later.)
        let sent = self.c.RequestCommitAsync()?;
        let mut m = MSG::default();
        for _ in 0..4 {
            unsafe {
                while PeekMessageW(&mut m, None, 0, WM_APP - 1, PM_REMOVE).as_bool() || PeekMessageW(&mut m, None, WM_APP + 1, u32::MAX, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
            }
            if sent.Status()?.0 != 0 {
                break;
            }
            std::thread::yield_now();
        }
        Ok(())
    }
}

/// Across: what of it stays put.
fn held(g: &Goal) -> f32 {
    g.x + g.w * (g.hold + 1.0) / 2.0
}

/// Point a shape's content at its part of the picture.
fn aim_art(b: &Blob, at: (f32, f32)) -> Result<()> {
    let g = &b.goal;
    if g.x.is_nan() {
        return Ok(());
    }
    let top = (g.base - g.up * g.h).round();
    b.brush.SetOffset(if g.up == 0.5 { Vector2 { X: at.0 - g.x, Y: at.1 - top + g.shift } } else { Vector2 { X: at.0 - g.x + g.shift, Y: at.1 - top } })
}

fn fill(s: &CompositionDrawingSurface, ctx: &ID3D11DeviceContext, w: u32, h: u32, px: &[u8]) -> Result<()> {
    if px.len() < (w * h * 4) as usize {
        return Err(E_INVALIDARG.into());
    }
    unsafe {
        let i: ICompositionDrawingSurfaceInterop = s.cast()?;
        let mut at = POINT::default();
        let tex: ID3D11Texture2D = i.BeginDraw(None, &mut at)?;
        let part = D3D11_BOX { left: at.x as u32, top: at.y as u32, front: 0, right: at.x as u32 + w, bottom: at.y as u32 + h, back: 1 };
        ctx.UpdateSubresource(&tex, 0, Some(&part), px.as_ptr() as *const _, w * 4, 0);
        i.EndDraw()
    }
}

/// Make a layered window take the mouse exactly here (its own pixels:
/// rectangle and corner radius) and nowhere else, showing nothing: a picture
/// too faint to see. Set once; Windows keeps it.
pub fn catch_mouse(hwnd: HWND, r: RECT, parts: &[(crate::gfx::Rect, f32)]) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w < 1 || h < 1 {
        return;
    }
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        if let Ok(dib) = CreateDIBSection(Some(mem), &bi, DIB_RGB_COLORS, &mut bits, None, 0) {
            let old = SelectObject(mem, dib.into());
            if !bits.is_null() {
                let px = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
                for (p, rad) in parts {
                    let (x0, y0) = ((p.x.round() as i32).clamp(0, w), (p.y.round() as i32).clamp(0, h));
                    let (x1, y1) = ((p.r().round() as i32).clamp(x0, w), (p.b().round() as i32).clamp(y0, h));
                    let rad = rad.min(p.w / 2.0).min(p.h / 2.0);
                    for y in y0..y1 {
                        let fy = y as f32 + 0.5;
                        let dy = (p.y + rad - fy).max(fy - (p.b() - rad)).max(0.0);
                        let cut = (rad - (rad * rad - dy * dy).max(0.0).sqrt()).round() as i32;
                        let (a, b) = ((x0 + cut).min(x1), (x1 - cut).max(x0));
                        if a < b {
                            px[(y * w + a) as usize..(y * w + b) as usize].fill(0x0100_0000);
                        }
                    }
                }
            }
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let _ = UpdateLayeredWindow(hwnd, Some(screen), Some(&POINT { x: r.left, y: r.top }), Some(&SIZE { cx: w, cy: h }), Some(mem), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
            SelectObject(mem, old);
            let _ = DeleteObject(dib.into());
        }
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
    }
}

/// A soft edge around what's drawn (not the see-through cards), in `c`, so
/// it's readable on any desktop. `px`: premultiplied BGRA; `r`: how far it reaches (pixels).
pub fn halo(px: &mut [u8], w: usize, h: usize, r: usize, c: Color) {
    halo_as(px, w, h, r, c, 1.9, 0.8);
}

/// The same, this strong (`most`: how solid it gets).
pub fn halo_as(px: &mut [u8], w: usize, h: usize, r: usize, c: Color, gain: f32, most: f32) {
    if w == 0 || h == 0 || r == 0 {
        return;
    }
    let mut a: Vec<u32> = px.chunks_exact(4).map(|p| if p[3] > 150 { p[3] as u32 } else { 0 }).collect();
    let mut tmp = vec![0u32; a.len()];
    let n = (2 * r + 1) as u32;
    for _ in 0..2 {
        for y in 0..h {
            let row = &a[y * w..(y + 1) * w];
            let mut sum: u32 = row.iter().take(r).sum();
            for x in 0..w {
                sum += row.get(x + r).copied().unwrap_or(0);
                tmp[y * w + x] = sum / n;
                if x >= r {
                    sum -= row[x - r];
                }
            }
        }
        for x in 0..w {
            let mut sum: u32 = (0..r.min(h)).map(|y| tmp[y * w + x]).sum();
            for y in 0..h {
                if y + r < h {
                    sum += tmp[(y + r) * w + x];
                }
                a[y * w + x] = sum / n;
                if y >= r {
                    sum -= tmp[(y - r) * w + x];
                }
            }
        }
    }
    for (p, s) in px.chunks_exact_mut(4).zip(a) {
        if s == 0 || p[3] == 255 {
            continue;
        }
        let k = (s as f32 / 255.0 * gain).min(most) * (1.0 - p[3] as f32 / 255.0);
        for (v, c) in p.iter_mut().zip([c.b, c.g, c.r, 1.0]) {
            *v = (*v as f32 + c * k * 255.0).min(255.0) as u8;
        }
    }
}

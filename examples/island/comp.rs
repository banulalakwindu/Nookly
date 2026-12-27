//! The island drawn by Windows' compositor (Windows.UI.Composition in a
//! window without a picture of its own). The program paints each piece once;
//! the springs run inside DWM.
//!
//! `Effect`, `shadow_pixels` and the way the springs drive one property set
//! are adapted from the `smooth-compose` crate of github.com/fursonek/smooth,
//! copyright (c) 2026 Smooth contributors, used under the MIT licence
//! (LICENSE-smooth-MIT.txt beside this file).

use windows::Foundation::{IPropertyValue, IReference, PropertyValue, Size, TimeSpan};
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::Graphics::Effects::{IGraphicsEffect, IGraphicsEffect_Impl, IGraphicsEffectSource, IGraphicsEffectSource_Impl};
use windows::System::DispatcherQueueController;
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows::Win32::Foundation::{E_INVALIDARG, HMODULE, HWND, POINT};
use windows::Win32::Graphics::Direct2D::CLSID_D2D1Saturation;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute};
use windows::Win32::System::WinRT::Composition::*;
use windows::Win32::System::WinRT::Graphics::Direct2D::*;
use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions};
use windows::core::*;
use windows_numerics::Vector2;

use crate::{Args, MARK, Pose, RAD, SPRING};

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
fn shadow_pixels(n: u32, reach: f32, corner: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half - reach;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (px, py) = ((x as f32 + 0.5 - half).abs(), (y as f32 + 0.5 - half).abs());
            let (qx, qy) = (px - edge + corner, py - edge + corner);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            let soft = (1.0 - (d / reach + 0.12).clamp(0.0, 1.0)).powi(3) * 0.62;
            out.extend_from_slice(&[0, 0, 0, (soft.clamp(0.0, 1.0) * 255.0).round() as u8]);
        }
    }
    out
}

fn color(rgb: u32, a: f32) -> Color {
    Color { A: (a * 255.0).round() as u8, R: (rgb >> 16) as u8, G: (rgb >> 8) as u8, B: rgb as u8 }
}

/// DIPs to an even number of pixels (halves of it are whole too).
fn whole_px(v: f32, k: f32) -> f32 {
    (v * k / 2.0).round() * 2.0
}

fn single(v: f32) -> Result<IReference<f32>> {
    PropertyValue::CreateSingle(v)?.cast()
}

pub struct Island {
    c: Compositor,
    props: CompositionPropertySet,
    k: f32,
    _target: DesktopWindowTarget,
    _queue: DispatcherQueueController,
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    icons: CompositionDrawingSurface,
}

/// A surface holding these pixels.
fn surface(dev: &CompositionGraphicsDevice, ctx: &ID3D11DeviceContext, w: u32, h: u32, px: &[u8]) -> Result<CompositionDrawingSurface> {
    let size = Size { Width: w as f32, Height: h as f32 };
    let s = dev.CreateDrawingSurface(size, DirectXPixelFormat::B8G8R8A8UIntNormalized, DirectXAlphaMode::Premultiplied)?;
    fill(&s, ctx, w, h, px)?;
    Ok(s)
}

fn fill(s: &CompositionDrawingSurface, ctx: &ID3D11DeviceContext, w: u32, h: u32, px: &[u8]) -> Result<()> {
    unsafe {
        let i: ICompositionDrawingSurfaceInterop = s.cast()?;
        let mut at = POINT::default();
        let tex: ID3D11Texture2D = i.BeginDraw(None, &mut at)?;
        let part = D3D11_BOX {
            left: at.x as u32,
            top: at.y as u32,
            front: 0,
            right: at.x as u32 + w,
            bottom: at.y as u32 + h,
            back: 1,
        };
        ctx.UpdateSubresource(&tex, 0, Some(&part), px.as_ptr() as *const _, w * 4, 0);
        i.EndDraw()
    }
}

impl Island {
    /// `size`: the window (pixels). `content`: the icons, painted once.
    pub fn new(hwnd: HWND, args: &Args, k: f32, size: (f32, f32), content: (u32, u32, Vec<u8>), at: Pose) -> Result<Island> {
        unsafe {
            let queue = CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_NONE,
            })?;
            let c = Compositor::new()?;
            let target = c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd, true)?;

            let (mut d3d, mut ctx) = (None, None);
            let kind = if args.warp { D3D_DRIVER_TYPE_WARP } else { D3D_DRIVER_TYPE_HARDWARE };
            D3D11CreateDevice(
                None,
                kind,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut d3d),
                None,
                Some(&mut ctx),
            )?;
            let (d3d, ctx) = (d3d.ok_or(Error::empty())?, ctx.ok_or(Error::empty())?);
            let dev = c.cast::<ICompositorInterop>()?.CreateGraphicsDevice(&d3d)?;

            // One set of numbers says where the island is; all else follows.
            let props = c.CreatePropertySet()?;
            props.InsertScalar(h!("x"), whole_px(at.cx, k))?;
            props.InsertScalar(h!("w"), whole_px(at.w, k))?;
            let expr = |e: String| -> Result<ExpressionAnimation> {
                let a = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
                a.SetReferenceParameter(h!("g"), &props)?;
                Ok(a)
            };
            // (Whole pixels at rest, or the icons go soft.)
            let (y, ih, rad) = ((crate::TOP * k).round(), (crate::ISLAND_H * k).round(), RAD * k);
            let whole = Vector2 { X: size.0, Y: size.1 };

            let root = c.CreateContainerVisual()?;
            root.SetSize(whole)?;
            target.SetRoot(&root)?;

            // The shadow: a small picture in nine parts.
            let (reach, corner) = ((14.0 * k).round(), rad.round());
            let inset = reach + corner;
            let n = inset as u32 * 2 + 2;
            let nine = c.CreateNineGridBrush()?;
            nine.SetInsets(inset)?;
            nine.SetSource(&c.CreateSurfaceBrushWithSurface(&surface(&dev, &ctx, n, n, &shadow_pixels(n, reach, corner))?)?)?;
            let shadow = c.CreateSpriteVisual()?;
            shadow.SetBrush(&nine)?;
            shadow.StartAnimation(h!("Offset"), &expr(format!("Vector3(g.x - g.w / 2 - {reach}, {}, 0)", y - reach + (3.0 * k).round()))?)?;
            shadow.StartAnimation(h!("Size"), &expr(format!("Vector2(g.w + {}, {})", reach * 2.0, ih + reach * 2.0))?)?;
            root.Children()?.InsertAtTop(&shadow)?;

            // The body, cut to the rounded shape.
            let body = c.CreateContainerVisual()?;
            body.SetSize(whole)?;
            let geo = c.CreateRoundedRectangleGeometry()?;
            geo.SetCornerRadius(Vector2 { X: rad, Y: rad })?;
            geo.StartAnimation(h!("Offset"), &expr(format!("Vector2(g.x - g.w / 2, {y})"))?)?;
            geo.StartAnimation(h!("Size"), &expr(format!("Vector2(g.w, {ih})"))?)?;
            body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
            root.Children()?.InsertAtTop(&body)?;
            let fill = |brush: &CompositionBrush| -> Result<()> {
                let v = c.CreateSpriteVisual()?;
                v.SetBrush(brush)?;
                v.StartAnimation(h!("Offset"), &expr(format!("Vector3(g.x - g.w / 2, {y}, 0)"))?)?;
                v.StartAnimation(h!("Size"), &expr(format!("Vector2(g.w, {ih})"))?)?;
                body.Children()?.InsertAtTop(&v)
            };
            let fade = |stops: &[(f32, Color)]| -> Result<CompositionBrush> {
                let b = c.CreateLinearGradientBrush()?;
                b.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
                b.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
                for (t, col) in stops {
                    b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(*t, *col)?)?;
                }
                b.cast()
            };
            if args.glass {
                // What's behind the window, blurred by DWM and always live.
                // (Windows 11's documented switch; see the note in main.rs.)
                let on = windows::core::BOOL(1);
                DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as *const _, 4)?;
                let src = CompositionEffectSourceParameter::Create(h!("behind"))?;
                let fx: IGraphicsEffect = Effect { id: CLSID_D2D1Saturation, value: 1.35, source: src.cast()? }.into();
                let b = c.CreateEffectFactory(&fx)?.CreateBrush()?;
                b.SetSourceParameter(h!("behind"), &c.CreateHostBackdropBrush()?)?;
                fill(&b.cast()?)?;
                fill(&c.CreateColorBrushWithColor(color(0x000000, 0.26))?.cast()?)?;
                fill(&fade(&[(0.0, color(0xFFFFFF, 0.10)), (0.45, color(0xFFFFFF, 0.0)), (1.0, color(0xFFFFFF, 0.04))])?)?;
            } else {
                fill(&c.CreateColorBrushWithColor(color(crate::SOLID, 1.0))?.cast()?)?;
            }

            // The icons, in the middle; the shape only uncovers them.
            let (cw, ch, px) = content;
            let art = surface(&dev, &ctx, cw, ch, &px)?;
            let icons = c.CreateSpriteVisual()?;
            icons.SetSize(Vector2 { X: cw as f32, Y: ch as f32 })?;
            icons.SetBrush(&c.CreateSurfaceBrushWithSurface(&art)?)?;
            icons.StartAnimation(h!("Offset"), &expr(format!("Vector3(g.x - {}, {y}, 0)", (cw / 2)))?)?;
            body.Children()?.InsertAtTop(&icons)?;
            if args.mark {
                let m = c.CreateSpriteVisual()?;
                m.SetBorderMode(CompositionBorderMode::Soft)?;
                m.SetBrush(&c.CreateColorBrushWithColor(color(0xFF00FF, 1.0))?)?;
                m.SetSize(Vector2 { X: MARK * k, Y: MARK * k })?;
                m.StartAnimation(h!("Offset"), &expr(format!("Vector3(g.x + g.w / 2 - {}, {}, 0)", 20.0 * k, y + (ih - MARK * k) / 2.0))?)?;
                body.Children()?.InsertAtTop(&m)?;
            }

            // The rim: a line of light along the edge.
            if args.glass {
                let line = c.CreateRoundedRectangleGeometry()?;
                line.SetCornerRadius(Vector2 { X: rad - 0.75, Y: rad - 0.75 })?;
                line.StartAnimation(h!("Offset"), &expr(format!("Vector2(g.x - g.w / 2 + 0.75, {})", y + 0.75))?)?;
                line.StartAnimation(h!("Size"), &expr(format!("Vector2(g.w - 1.5, {})", ih - 1.5))?)?;
                let shape = c.CreateSpriteShapeWithGeometry(&line)?;
                shape.SetStrokeThickness(1.5)?;
                shape.SetStrokeBrush(&fade(&[(0.0, color(0xFFFFFF, 0.55)), (0.5, color(0xFFFFFF, 0.14)), (1.0, color(0xFFFFFF, 0.32))])?)?;
                let rim = c.CreateShapeVisual()?;
                rim.SetSize(whole)?;
                rim.Shapes()?.Append(&shape)?;
                root.Children()?.InsertAtTop(&rim)?;
            }
            Ok(Island { c, props, k, _target: target, _queue: queue, device: d3d, ctx, icons: art })
        }
    }

    /// New icons (the same size).
    pub fn paint(&self, (w, h, px): (u32, u32, Vec<u8>)) -> Result<()> {
        fill(&self.icons, &self.ctx, w, h, &px)
    }

    /// Give back what painting holds; the picture stays with DWM. (There is
    /// no Direct2D device here to clear: the icons come from a `Gfx` without
    /// the GPU, already gone. This compositor commits by itself.)
    pub fn trim(&self) {
        unsafe {
            self.ctx.ClearState();
            self.ctx.Flush();
            if let Ok(d) = self.device.cast::<windows::Win32::Graphics::Dxgi::IDXGIDevice3>() {
                d.Trim();
            }
        }
    }

    /// Head for a place, from wherever it is and as fast as it moves now.
    pub fn go(&self, to: Pose) -> Result<()> {
        for (name, v) in [(h!("x"), to.cx), (h!("w"), to.w)] {
            let a = self.c.CreateSpringScalarAnimation()?;
            a.SetDampingRatio(SPRING.1)?;
            // (The "period" is the inverse of the angular frequency.)
            a.SetPeriod(TimeSpan { Duration: (1e7 / SPRING.0) as i64 })?;
            a.SetFinalValue(&single(whole_px(v, self.k))?)?;
            self.props.StartAnimation(name, &a)?;
        }
        Ok(())
    }
}


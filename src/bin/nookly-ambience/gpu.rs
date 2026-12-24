//! The overlay's picture: D3D11 device, a composition swap chain with
//! premultiplied alpha, DirectComposition to show it, and Direct2D drawing
//! every sprite with one batch from a small atlas.
//!
//! Only the 32 px tiles whose content changed are redrawn and handed to
//! DWM, and a still picture presents nothing. What it costs is mostly DWM
//! recomposing what changed, and that grows with the area that changes,
//! though not in proportion (iGPU power at 1080p, 30 fps: one flake +55 mW,
//! a 100 px band of snow +390 mW, the whole screen +600 mW; the number of
//! dirty rectangles made no difference). So the levers are frame rate, how
//! long things fall, and pausing; see main.rs.
//!
//! A tile's content is fingerprinted by the sprites on it. The swap chain
//! takes turns between two buffers, so the one drawn into holds the frame
//! before last: a tile is redrawn where it differs from that buffer, and
//! reported to DWM where it differs from the frame on screen. A frame that
//! changes nothing presents nothing.

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::*;

/// Atlas cell size in pixels.
const CELL: u32 = 32;
/// Cells in the atlas (side by side).
const CELLS: u32 = 9;
/// Each cell's slot: the cell with a transparent gap either side (smooth
/// sampling at a cell's edge would otherwise bleed in a sliver of its
/// neighbour: a thin line beside each flake).
const GAP: u32 = 2;
const SLOT: u32 = CELL + 2 * GAP;
/// Dirty-tile size in pixels.
const TILE: usize = 32;

/// What a sprite shows (an atlas cell).
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Cell {
    /// A soft round flake.
    Flake = 0,
    /// Settled snow: solid, its top edge soft.
    Drift = 1,
    /// A falling raindrop's streak: a thin line, faint at its tail.
    Streak = 2,
    /// Water lying on an edge: clear, its surface catching the light.
    Film = 3,
    /// The ring a drop leaves where it lands.
    Ring = 4,
    /// A thin wet sheen (water down a window's side): soft across, even
    /// along.
    Sheet = 5,
    /// A cherry blossom petal (rounded, a notch at its tip).
    Petal = 6,
    /// A leaf: pointed at both ends, its midrib showing.
    Leaf = 7,
    /// The inside of deep snow: as `Drift`, without its soft top.
    Solid = 8,
}

#[derive(Clone, Copy)]
pub struct Sprite {
    pub rect: D2D_RECT_F,
    pub cell: Cell,
    pub alpha: f32,
    /// Its colour (white: 1, 1, 1).
    pub rgb: [f32; 3],
    /// Turned about its centre, radians clockwise (0: upright).
    pub rot: f32,
}

impl Sprite {
    pub fn new(rect: D2D_RECT_F, cell: Cell, alpha: f32) -> Sprite {
        Sprite {
            rect,
            cell,
            alpha,
            rgb: [1.0; 3],
            rot: 0.0,
        }
    }

    /// The box it covers on screen (turned ones cover more).
    fn bounds(&self) -> D2D_RECT_F {
        if self.rot == 0.0 {
            return self.rect;
        }
        let r = self.rect;
        let (cx, cy) = ((r.left + r.right) * 0.5, (r.top + r.bottom) * 0.5);
        let (hw, hh) = ((r.right - r.left) * 0.5, (r.bottom - r.top) * 0.5);
        let (s, c) = self.rot.sin_cos();
        let (ex, ey) = (hw * c.abs() + hh * s.abs(), hw * s.abs() + hh * c.abs());
        D2D_RECT_F {
            left: cx - ex,
            top: cy - ey,
            right: cx + ex,
            bottom: cy + ey,
        }
    }

    /// Its turn as a transform about its centre.
    fn transform(&self) -> windows_numerics::Matrix3x2 {
        let r = self.rect;
        let (cx, cy) = ((r.left + r.right) * 0.5, (r.top + r.bottom) * 0.5);
        let (s, c) = self.rot.sin_cos();
        windows_numerics::Matrix3x2 {
            M11: c,
            M12: s,
            M21: -s,
            M22: c,
            M31: cx - cx * c + cy * s,
            M32: cy - cx * s - cy * c,
        }
    }
}

pub struct Surface {
    swap: IDXGISwapChain1,
    dc: ID2D1DeviceContext3,
    atlas: ID2D1Bitmap1,
    batch: ID2D1SpriteBatch,
    cols: usize,
    rows: usize,
    /// Buffer size in pixels (the last row and column of tiles stick out).
    w: i32,
    h: i32,
    /// Each tile's fingerprint in each of the two buffers (None: not yet
    /// drawn), which of them is drawn into next, and the picture now.
    held: [Option<Vec<u64>>; 2],
    back: usize,
    now: Vec<u64>,
    /// Tiles to redraw (they differ from the back buffer), and tiles that
    /// change on screen.
    dirty: Vec<bool>,
    changed: Vec<bool>,
    /// Per sprite: its tile range (c0, c1, r0, r1).
    span: Vec<(u16, u16, u16, u16)>,
    // Per frame scratch, kept to avoid allocating.
    rects: Vec<D2D_RECT_F>,
    srcs: Vec<D2D_RECT_U>,
    colors: Vec<D2D1_COLOR_F>,
    turns: Vec<windows_numerics::Matrix3x2>,
    runs: Vec<RECT>,
    /// Presents so far, and frames with nothing to present (for the spike).
    pub presents: u64,
    pub skipped: u64,
    /// Presents that didn't succeed, and the last such result.
    pub failed: u64,
    pub last_hr: i32,
    // Kept alive for as long as the picture shows.
    _target: IDCompositionTarget,
    _visual: IDCompositionVisual,
    _comp: IDCompositionDevice,
}

/// The atlas: premultiplied white cells.
fn atlas_pixels() -> Vec<u8> {
    let (w, h) = (SLOT * CELLS, CELL);
    let mut px = vec![0u8; (w * h * 4) as usize];
    let mut put = |x: u32, y: u32, a: f32| {
        let v = (a.clamp(0.0, 1.0) * 255.0) as u8;
        let i = ((y * w + x) * 4) as usize;
        px[i..i + 4].copy_from_slice(&[v, v, v, v]);
    };
    let c = (CELL as f32 - 1.0) / 2.0;
    for y in 0..CELL {
        for x in 0..CELL {
            // Flake: alpha falling off to the edge.
            let d = ((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt() / c;
            let a = ((1.0 - d).clamp(0.0, 1.0) * 1.6).min(1.0);
            put(GAP + x, y, a * a * 0.92);
            // Drift: solid, the top eighth fading in.
            let t = (y as f32 + 0.5) / (CELL as f32 / 8.0);
            put(SLOT + GAP + x, y, t.min(1.0) * 0.94);
            // Streak: a narrow line across, brightest at its head (bottom).
            let across = ((x as f32 - c) / 9.0).powi(2);
            let along = (y as f32 + 0.5) / CELL as f32;
            put(2 * SLOT + GAP + x, y, (-across).exp() * along.powf(1.5));
            // Film: clear water, a bright line where its surface is.
            // (A bright surface line over clear water: mostly see-through.)
            let f = if y < 8 { 0.95 - y as f32 * 0.08 } else { 0.26 };
            put(3 * SLOT + GAP + x, y, f);
            // Ring: a thin circle.
            let ring = (-((d - 0.78) / 0.1).powi(2)).exp();
            put(4 * SLOT + GAP + x, y, ring);
            // Sheet: soft across, even along.
            put(5 * SLOT + GAP + x, y, (-((x as f32 - c) / 8.0).powi(2)).exp());
            // Petal and leaf, in -1..1 across (u) and along (v).
            let (u, v) = ((x as f32 - c) / c, (y as f32 - c) / c);
            let soft = |inside: f32| (inside * 6.0).clamp(0.0, 1.0);
            // Petal: an oval a little wider toward its tip (top), with a
            // small notch cut in the tip, and a paler base.
            let pw = 0.62 * (1.0 - v * v).max(0.0).sqrt() * (0.85 - 0.15 * v);
            let mut pa = soft(1.0 - (u / pw.max(0.01)).abs()) * if v.abs() < 0.97 { 1.0 } else { 0.0 };
            if v < -0.62 && u.abs() < (-0.62 - v) * 0.55 {
                pa = 0.0;
            }
            put(6 * SLOT + GAP + x, y, pa * (0.8 + 0.2 * (-v).max(0.0)));
            // Leaf: pointed both ends, a darker midrib down it, a stalk.
            let lw = 0.46 * (1.0 - v * v).max(0.0).powf(0.8);
            let mut la = soft(1.0 - (u / lw.max(0.01)).abs()) * if v.abs() < 0.98 { 1.0 } else { 0.0 };
            if u.abs() < 0.045 && v > -0.85 {
                la *= 0.62;
            }
            if v > 0.86 && u.abs() < 0.05 {
                la = 0.9;
            }
            put(7 * SLOT + GAP + x, y, la);
            put(8 * SLOT + GAP + x, y, 0.94);
        }
    }
    px
}

/// A sprite's fingerprint (order-independent when summed).
fn fingerprint(s: &Sprite) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for v in [
        s.rect.left.to_bits(),
        s.rect.top.to_bits(),
        s.rect.right.to_bits(),
        s.rect.bottom.to_bits(),
        s.alpha.to_bits(),
        s.cell as u32,
        s.rgb[0].to_bits(),
        s.rgb[1].to_bits(),
        s.rgb[2].to_bits(),
        s.rot.to_bits(),
    ] {
        h = (h ^ v as u64).wrapping_mul(0x100_0000_01b3);
    }
    h | 1
}

impl Surface {
    pub fn new(hwnd: HWND, w: u32, h: u32) -> Result<Self> {
        unsafe {
            let mut d3d = None;
            // Hardware first; WARP if the GPU refuses (remote sessions, odd drivers).
            let mut made = Err(Error::from(E_FAIL));
            for kind in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
                made = D3D11CreateDevice(
                    None,
                    kind,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut d3d),
                    None,
                    None,
                );
                if made.is_ok() {
                    break;
                }
            }
            made?;
            let d3d: ID3D11Device = d3d.ok_or_else(|| Error::from(E_FAIL))?;
            let dxgi: IDXGIDevice = d3d.cast()?;
            let factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: w,
                Height: h,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            };
            let swap = factory.CreateSwapChainForComposition(&dxgi, &desc, None)?;

            let d2f: ID2D1Factory4 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dev = d2f.CreateDevice(&dxgi)?;
            let dc = dev.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let buffer: IDXGISurface = swap.GetBuffer(0)?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let target = dc.CreateBitmapFromDxgiSurface(&buffer, Some(&props))?;
            dc.SetTarget(&target);
            // Sprite batches draw only without antialiasing.
            dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);

            let px = atlas_pixels();
            let aprops = D2D1_BITMAP_PROPERTIES1 {
                bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
                ..props
            };
            let atlas = dc.CreateBitmap(
                D2D_SIZE_U {
                    width: SLOT * CELLS,
                    height: CELL,
                },
                Some(px.as_ptr() as _),
                SLOT * CELLS * 4,
                &aprops,
            )?;
            let batch = dc.CreateSpriteBatch()?;

            let comp: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let ctarget = comp.CreateTargetForHwnd(hwnd, true)?;
            let visual = comp.CreateVisual()?;
            visual.SetContent(&swap)?;
            ctarget.SetRoot(&visual)?;
            comp.Commit()?;
            let (cols, rows) = ((w as usize).div_ceil(TILE), (h as usize).div_ceil(TILE));
            let n = cols * rows;
            Ok(Surface {
                swap,
                dc,
                atlas,
                batch,
                cols,
                rows,
                w: w as i32,
                h: h as i32,
                held: [None, None],
                back: 0,
                now: vec![0; n],
                dirty: vec![false; n],
                changed: vec![false; n],
                span: Vec::new(),
                rects: Vec::new(),
                srcs: Vec::new(),
                colors: Vec::new(),
                turns: Vec::new(),
                runs: Vec::new(),
                presents: 0,
                skipped: 0,
                failed: 0,
                last_hr: 0,
                _target: ctarget,
                _visual: visual,
                _comp: comp,
            })
        }
    }

    /// One frame: redraw and recompose only the tiles whose sprites changed.
    pub fn draw(&mut self, sprites: &[Sprite]) -> Result<()> {
        let (cols, rows) = (self.cols as i32, self.rows as i32);
        self.now.iter_mut().for_each(|t| *t = 0);
        self.span.clear();
        for s in sprites {
            let r = s.bounds();
            let c0 = ((r.left.floor() as i32) / TILE as i32).clamp(0, cols - 1);
            let c1 = ((r.right.ceil() as i32 - 1) / TILE as i32).clamp(0, cols - 1);
            let r0 = ((r.top.floor() as i32) / TILE as i32).clamp(0, rows - 1);
            let r1 = ((r.bottom.ceil() as i32 - 1) / TILE as i32).clamp(0, rows - 1);
            self.span.push((c0 as u16, c1 as u16, r0 as u16, r1 as u16));
            let f = fingerprint(s);
            for ty in r0..=r1 {
                for tx in c0..=c1 {
                    let t = &mut self.now[ty as usize * self.cols + tx as usize];
                    *t = t.wrapping_add(f);
                }
            }
        }
        let mut any = false;
        let front = &self.held[1 - self.back];
        let back = &self.held[self.back];
        for i in 0..self.now.len() {
            self.dirty[i] = back.as_ref().is_none_or(|b| b[i] != self.now[i]);
            self.changed[i] = front.as_ref().is_none_or(|f| f[i] != self.now[i]);
            any |= self.changed[i] || self.dirty[i];
        }
        if !any {
            self.skipped += 1;
            return Ok(());
        }
        // A sprite drawn on a dirty tile is drawn whole, so every tile it
        // covers must be cleared too (or it would blend over itself there).
        for _ in 0..4 {
            let mut grew = false;
            for &(c0, c1, r0, r1) in &self.span {
                let mut touches = false;
                let mut all = true;
                for ty in r0..=r1 {
                    for tx in c0..=c1 {
                        let d = self.dirty[ty as usize * self.cols + tx as usize];
                        touches |= d;
                        all &= d;
                    }
                }
                if touches && !all {
                    for ty in r0..=r1 {
                        for tx in c0..=c1 {
                            self.dirty[ty as usize * self.cols + tx as usize] = true;
                        }
                    }
                    grew = true;
                }
            }
            if !grew {
                break;
            }
        }
        self.rects.clear();
        self.srcs.clear();
        self.colors.clear();
        self.turns.clear();
        let turned = sprites.iter().any(|s| s.rot != 0.0);
        for (s, &(c0, _, r0, _)) in sprites.iter().zip(&self.span) {
            // (All of its tiles are dirty or none: the first one tells.)
            if !self.dirty[r0 as usize * self.cols + c0 as usize] {
                continue;
            }
            self.rects.push(s.rect);
            let x = s.cell as u32 * SLOT + GAP;
            self.srcs.push(D2D_RECT_U {
                left: x,
                top: 0,
                right: x + CELL,
                bottom: CELL,
            });
            // (Premultiplied, as the atlas is.)
            let a = s.alpha;
            self.colors.push(D2D1_COLOR_F {
                r: s.rgb[0] * a,
                g: s.rgb[1] * a,
                b: s.rgb[2] * a,
                a,
            });
            if turned {
                self.turns.push(if s.rot == 0.0 {
                    windows_numerics::Matrix3x2::identity()
                } else {
                    s.transform()
                });
            }
        }
        // What DWM recomposes: what changed on screen, and what was redrawn.
        for i in 0..self.changed.len() {
            self.changed[i] |= self.dirty[i];
        }
        self.runs.clear();
        for ty in 0..self.rows {
            let mut tx = 0;
            while tx < self.cols {
                if self.changed[ty * self.cols + tx] {
                    let start = tx;
                    while tx < self.cols && self.changed[ty * self.cols + tx] {
                        tx += 1;
                    }
                    // (DXGI refuses the whole present if a rectangle reaches
                    // past the buffer.)
                    self.runs.push(RECT {
                        left: (start * TILE) as i32,
                        top: (ty * TILE) as i32,
                        right: ((tx * TILE) as i32).min(self.w),
                        bottom: (((ty + 1) * TILE) as i32).min(self.h),
                    });
                } else {
                    tx += 1;
                }
            }
        }
        unsafe {
            self.batch.Clear();
            if !self.rects.is_empty() {
                self.batch.AddSprites(
                    self.rects.len() as u32,
                    self.rects.as_ptr(),
                    Some(self.srcs.as_ptr()),
                    Some(self.colors.as_ptr()),
                    if turned { Some(self.turns.as_ptr()) } else { None },
                    std::mem::size_of::<D2D_RECT_F>() as u32,
                    std::mem::size_of::<D2D_RECT_U>() as u32,
                    std::mem::size_of::<D2D1_COLOR_F>() as u32,
                    if turned {
                        std::mem::size_of::<windows_numerics::Matrix3x2>() as u32
                    } else {
                        0
                    },
                )?;
            }
            self.dc.BeginDraw();
            // Clear only the tiles being redrawn (runs of them along rows).
            for ty in 0..self.rows {
                let mut tx = 0;
                while tx < self.cols {
                    if !self.dirty[ty * self.cols + tx] {
                        tx += 1;
                        continue;
                    }
                    let start = tx;
                    while tx < self.cols && self.dirty[ty * self.cols + tx] {
                        tx += 1;
                    }
                    let r = D2D_RECT_F {
                        left: (start * TILE) as f32,
                        top: (ty * TILE) as f32,
                        right: (tx * TILE) as f32,
                        bottom: ((ty + 1) * TILE) as f32,
                    };
                    self.dc.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_ALIASED);
                    self.dc.Clear(Some(&D2D1_COLOR_F::default()));
                    self.dc.PopAxisAlignedClip();
                }
            }
            if !self.rects.is_empty() {
                self.dc.DrawSpriteBatch(
                    &self.batch,
                    0,
                    self.rects.len() as u32,
                    &self.atlas,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    D2D1_SPRITE_OPTIONS_NONE,
                );
            }
            self.dc.EndDraw(None, None)?;
            // The first present of each buffer shows it whole.
            let hr = if self.held[1 - self.back].is_none() {
                self.swap.Present(1, DXGI_PRESENT(0))
            } else {
                let p = DXGI_PRESENT_PARAMETERS {
                    DirtyRectsCount: self.runs.len() as u32,
                    pDirtyRects: self.runs.as_mut_ptr(),
                    ..Default::default()
                };
                self.swap.Present1(1, DXGI_PRESENT(0), &p)
            };
            if hr.0 != 0 {
                self.failed += 1;
                self.last_hr = hr.0;
            }
            let shown = hr.ok();
            self.presents += 1;
            match &mut self.held[self.back] {
                Some(b) => b.copy_from_slice(&self.now),
                b => *b = Some(self.now.clone()),
            }
            self.back = 1 - self.back;
            shown
        }
    }
}

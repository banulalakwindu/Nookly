//! The overlay's picture: D3D11 device, a composition swap chain with
//! premultiplied alpha, DirectComposition to show it, and two draw calls a
//! frame: one clears the tiles that change, one draws every sprite on them
//! from a small atlas (sprite.hlsl). The screens share one device.
//!
//! Only the 32 px tiles whose content changed are redrawn, and a still
//! picture presents nothing. DWM is told of what changed in a few large
//! rectangles, not many small ones: each rectangle costs the processor (the
//! hundreds that snow or rain used to list were four fifths of all that
//! Ambience cost it), while their area hardly does. The other levers are
//! frame rate, how much of it can be seen, and pausing; see main.rs.
//!
//! A tile's content is fingerprinted by the sprites on it. The swap chain
//! takes turns between two buffers, so the one drawn into holds the frame
//! before last: a tile is redrawn where it differs from that buffer, and
//! reported to DWM where it differs from the frame on screen. A frame that
//! changes nothing presents nothing.

use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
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
pub const TILE: usize = 32;
/// Tiles along each side of a block: DWM is told of one rectangle in each.
const BLOCK: usize = 16;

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

#[derive(Clone, Copy, PartialEq)]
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

}

/// A sprite as the graphics card gets it (sprite.hlsl).
#[derive(Clone, Copy)]
#[repr(C)]
struct Quad {
    rect: [f32; 4],
    /// Premultiplied, as the atlas is; all nothing for clearing.
    colour: [u8; 4],
    rot: f32,
    cell: f32,
}

/// What the screens share: the device, and how it draws sprites.
pub struct Card {
    d3d: ID3D11Device,
    ctx: ID3D11DeviceContext,
    factory: IDXGIFactory2,
    comp: IDCompositionDevice,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    layout: ID3D11InputLayout,
    over: ID3D11BlendState,
    solid: ID3D11RasterizerState,
    smooth: ID3D11SamplerState,
    atlas: ID3D11ShaderResourceView,
}

pub struct Surface {
    swap: IDXGISwapChain1,
    card: Rc<Card>,
    view: ID3D11RenderTargetView,
    screen: ID3D11Buffer,
    /// This frame's quads, on the card; and how many fit.
    buf: Option<ID3D11Buffer>,
    room: usize,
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
    quads: Vec<Quad>,
    runs: Vec<RECT>,
    /// Presents so far, and frames with nothing to present (for the spike).
    pub presents: u64,
    pub skipped: u64,
    /// Tiles redrawn so far (for the spike).
    pub tiles: u64,
    /// Presents that didn't succeed, and the last such result.
    pub failed: u64,
    pub last_hr: i32,
    // Kept alive for as long as the picture shows.
    _target: IDCompositionTarget,
    _visual: IDCompositionVisual,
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
    let two = |a: f32, b: f32| (a.to_bits() as u64) << 32 | b.to_bits() as u64;
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for v in [
        two(s.rect.left, s.rect.top),
        two(s.rect.right, s.rect.bottom),
        two(s.alpha, s.rot),
        two(s.rgb[0], s.rgb[1]),
        two(s.rgb[2], s.cell as u32 as f32),
    ] {
        h = (h ^ v).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h ^= h >> 29;
    }
    h | 1
}

/// The graphics card each screen is plugged into. A laptop can have one
/// screen on each of its two: drawn on the other one, every frame has to be
/// carried across, and that costs Windows far more than the drawing does.
pub fn adapters() -> Vec<(RECT, IDXGIAdapter)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(factory) = CreateDXGIFactory2::<IDXGIFactory2>(DXGI_CREATE_FACTORY_FLAGS(0)) else { return out };
        for a in (0..).map_while(|i| factory.EnumAdapters(i).ok()) {
            for o in (0..).map_while(|i| a.EnumOutputs(i).ok()) {
                if let Ok(d) = o.GetDesc() {
                    out.push((d.DesktopCoordinates, a.clone()));
                }
            }
        }
    }
    out
}

impl Card {
    /// On that graphics card, or on the one Windows gives first.
    pub fn new(on: Option<&IDXGIAdapter>) -> Result<Rc<Card>> {
        unsafe {
            let (mut d3d, mut ctx) = (None, None);
            // Hardware first; WARP if the GPU refuses (remote sessions, odd drivers).
            let mut made = Err(Error::from(E_FAIL));
            for (on, kind) in [(on, D3D_DRIVER_TYPE_UNKNOWN), (None, D3D_DRIVER_TYPE_HARDWARE), (None, D3D_DRIVER_TYPE_WARP)] {
                if on.is_none() && kind == D3D_DRIVER_TYPE_UNKNOWN {
                    continue;
                }
                made = D3D11CreateDevice(
                    on,
                    kind,
                    HMODULE::default(),
                    // (One thread draws, and little: no worker threads of
                    // the driver's for it.)
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut d3d),
                    None,
                    Some(&mut ctx),
                );
                if made.is_ok() {
                    break;
                }
            }
            made?;
            let fail = || Error::from(E_FAIL);
            let d3d: ID3D11Device = d3d.ok_or_else(fail)?;
            let ctx = ctx.ok_or_else(fail)?;
            let dxgi: IDXGIDevice = d3d.cast()?;
            let factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;

            let vcode = include_bytes!("sprite.vs.cso");
            let (mut vs, mut ps, mut layout) = (None, None, None);
            d3d.CreateVertexShader(vcode, None, Some(&mut vs))?;
            d3d.CreatePixelShader(include_bytes!("sprite.ps.cso"), None, Some(&mut ps))?;
            let part = |name: PCSTR, format: DXGI_FORMAT, at: usize| D3D11_INPUT_ELEMENT_DESC {
                SemanticName: name,
                Format: format,
                AlignedByteOffset: at as u32,
                InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA,
                InstanceDataStepRate: 1,
                ..Default::default()
            };
            let parts = [
                part(s!("RECT"), DXGI_FORMAT_R32G32B32A32_FLOAT, std::mem::offset_of!(Quad, rect)),
                part(s!("COLOUR"), DXGI_FORMAT_R8G8B8A8_UNORM, std::mem::offset_of!(Quad, colour)),
                part(s!("ROT"), DXGI_FORMAT_R32_FLOAT, std::mem::offset_of!(Quad, rot)),
                part(s!("CELL"), DXGI_FORMAT_R32_FLOAT, std::mem::offset_of!(Quad, cell)),
            ];
            d3d.CreateInputLayout(&parts, vcode, Some(&mut layout))?;

            let mut blend = D3D11_BLEND_DESC::default();
            blend.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            let mut over = None;
            d3d.CreateBlendState(&blend, Some(&mut over))?;
            let mut solid = None;
            d3d.CreateRasterizerState(
                &D3D11_RASTERIZER_DESC {
                    FillMode: D3D11_FILL_SOLID,
                    CullMode: D3D11_CULL_NONE,
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                Some(&mut solid),
            )?;
            let mut smooth = None;
            d3d.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_LINEAR_MIP_POINT,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    ComparisonFunc: D3D11_COMPARISON_NEVER,
                    ..Default::default()
                },
                Some(&mut smooth),
            )?;

            let px = atlas_pixels();
            let (mut tex, mut atlas) = (None, None);
            d3d.CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    Width: SLOT * CELLS,
                    Height: CELL,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_IMMUTABLE,
                    BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                    ..Default::default()
                },
                Some(&D3D11_SUBRESOURCE_DATA {
                    pSysMem: px.as_ptr() as _,
                    SysMemPitch: SLOT * CELLS * 4,
                    SysMemSlicePitch: 0,
                }),
                Some(&mut tex),
            )?;
            d3d.CreateShaderResourceView(&tex.ok_or_else(fail)?, None, Some(&mut atlas))?;
            Ok(Rc::new(Card {
                comp: DCompositionCreateDevice(&dxgi)?,
                factory,
                vs: vs.ok_or_else(fail)?,
                ps: ps.ok_or_else(fail)?,
                layout: layout.ok_or_else(fail)?,
                over: over.ok_or_else(fail)?,
                solid: solid.ok_or_else(fail)?,
                smooth: smooth.ok_or_else(fail)?,
                atlas: atlas.ok_or_else(fail)?,
                ctx,
                d3d,
            }))
        }
    }
}

impl Surface {
    pub fn new(card: &Rc<Card>, hwnd: HWND, w: u32, h: u32) -> Result<Self> {
        unsafe {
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
            let swap = card.factory.CreateSwapChainForComposition(&card.d3d, &desc, None)?;
            // (With this kind of swap chain, buffer 0 is always the one to
            // draw into next.)
            let back: ID3D11Texture2D = swap.GetBuffer(0)?;
            let (mut view, mut screen) = (None, None);
            card.d3d.CreateRenderTargetView(&back, None, Some(&mut view))?;
            let atlas = (SLOT * CELLS) as f32;
            let about = [2.0 / w as f32, 2.0 / h as f32, SLOT as f32 / atlas, GAP as f32 / atlas, CELL as f32 / atlas, 0.0, 0.0, 0.0];
            card.d3d.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: std::mem::size_of_val(&about) as u32,
                    Usage: D3D11_USAGE_IMMUTABLE,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    ..Default::default()
                },
                Some(&D3D11_SUBRESOURCE_DATA {
                    pSysMem: about.as_ptr() as _,
                    ..Default::default()
                }),
                Some(&mut screen),
            )?;

            let comp = &card.comp;
            let ctarget = comp.CreateTargetForHwnd(hwnd, true)?;
            let visual = comp.CreateVisual()?;
            visual.SetContent(&swap)?;
            ctarget.SetRoot(&visual)?;
            comp.Commit()?;
            let (cols, rows) = ((w as usize).div_ceil(TILE), (h as usize).div_ceil(TILE));
            let n = cols * rows;
            Ok(Surface {
                swap,
                card: card.clone(),
                view: view.ok_or_else(|| Error::from(E_FAIL))?,
                screen: screen.ok_or_else(|| Error::from(E_FAIL))?,
                buf: None,
                room: 0,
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
                quads: Vec::new(),
                runs: Vec::new(),
                presents: 0,
                skipped: 0,
                tiles: 0,
                failed: 0,
                last_hr: 0,
                _target: ctarget,
                _visual: visual,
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
        self.tiles += self.dirty.iter().filter(|d| **d).count() as u64;
        self.quads.clear();
        // Clear only the tiles being redrawn (runs of them along rows).
        for ty in 0..self.rows {
            let row = &self.dirty[ty * self.cols..(ty + 1) * self.cols];
            let mut tx = 0;
            while tx < self.cols {
                if !row[tx] {
                    tx += 1;
                    continue;
                }
                let start = tx;
                while tx < self.cols && row[tx] {
                    tx += 1;
                }
                self.quads.push(Quad {
                    rect: [(start * TILE) as f32, (ty * TILE) as f32, (tx * TILE) as f32, ((ty + 1) * TILE) as f32],
                    colour: [0; 4],
                    rot: 0.0,
                    cell: 0.0,
                });
            }
        }
        let clears = self.quads.len();
        for (s, &(c0, _, r0, _)) in sprites.iter().zip(&self.span) {
            // (All of its tiles are dirty or none: the first one tells.)
            if !self.dirty[r0 as usize * self.cols + c0 as usize] {
                continue;
            }
            let part = |v: f32| (v * s.alpha * 255.0 + 0.5) as u8;
            self.quads.push(Quad {
                rect: [s.rect.left, s.rect.top, s.rect.right, s.rect.bottom],
                colour: [part(s.rgb[0]), part(s.rgb[1]), part(s.rgb[2]), part(1.0)],
                rot: s.rot,
                cell: s.cell as u32 as f32,
            });
        }
        // What DWM recomposes: what changed on screen, and what was redrawn.
        for i in 0..self.changed.len() {
            self.changed[i] |= self.dirty[i];
        }
        self.runs.clear();
        for by in (0..self.rows).step_by(BLOCK) {
            for bx in (0..self.cols).step_by(BLOCK) {
                let (mut l, mut t, mut r, mut b) = (usize::MAX, usize::MAX, 0, 0);
                for y in by..(by + BLOCK).min(self.rows) {
                    for x in bx..(bx + BLOCK).min(self.cols) {
                        if self.changed[y * self.cols + x] {
                            (l, t, r, b) = (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1));
                        }
                    }
                }
                if r > 0 {
                    // (DXGI refuses the whole present if a rectangle reaches
                    // past the buffer.)
                    self.runs.push(RECT {
                        left: (l * TILE) as i32,
                        top: (t * TILE) as i32,
                        right: ((r * TILE) as i32).min(self.w),
                        bottom: ((b * TILE) as i32).min(self.h),
                    });
                }
            }
        }
        // (Nearly everywhere: one around them all.)
        if self.runs.len() > 4 {
            let all = self.runs.iter().copied().reduce(|a, b| RECT {
                left: a.left.min(b.left),
                top: a.top.min(b.top),
                right: a.right.max(b.right),
                bottom: a.bottom.max(b.bottom),
            });
            self.runs.clear();
            self.runs.extend(all);
        }
        unsafe {
            self.paint(clears)?;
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

    /// Clear the tiles (the first `clears` quads), then draw the sprites.
    fn paint(&mut self, clears: usize) -> Result<()> {
        let n = self.quads.len();
        let c = &self.card;
        unsafe {
            if self.room < n || self.buf.is_none() {
                self.room = n.next_power_of_two().max(512);
                self.buf = None;
                c.d3d.CreateBuffer(
                    &D3D11_BUFFER_DESC {
                        ByteWidth: (self.room * std::mem::size_of::<Quad>()) as u32,
                        Usage: D3D11_USAGE_DYNAMIC,
                        BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32,
                        CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                        ..Default::default()
                    },
                    None,
                    Some(&mut self.buf),
                )?;
            }
            let buf = self.buf.as_ref().ok_or_else(|| Error::from(E_FAIL))?;
            let mut to = D3D11_MAPPED_SUBRESOURCE::default();
            c.ctx.Map(buf, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut to))?;
            std::ptr::copy_nonoverlapping(self.quads.as_ptr(), to.pData as *mut Quad, n);
            c.ctx.Unmap(buf, 0);

            // (Presenting lets go of the buffer drawn into, and another
            // screen may have drawn since: say it all again.)
            c.ctx.OMSetRenderTargets(Some(&[Some(self.view.clone())]), None);
            c.ctx.RSSetViewports(Some(&[D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: self.w as f32,
                Height: self.h as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            }]));
            c.ctx.RSSetState(&c.solid);
            c.ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            c.ctx.IASetInputLayout(&c.layout);
            let (stride, zero) = (std::mem::size_of::<Quad>() as u32, 0u32);
            c.ctx.IASetVertexBuffers(0, 1, Some(&Some(buf.clone())), Some(&stride), Some(&zero));
            c.ctx.VSSetShader(&c.vs, None);
            c.ctx.VSSetConstantBuffers(0, Some(&[Some(self.screen.clone())]));
            c.ctx.PSSetShader(&c.ps, None);
            c.ctx.PSSetShaderResources(0, Some(&[Some(c.atlas.clone())]));
            c.ctx.PSSetSamplers(0, Some(&[Some(c.smooth.clone())]));
            c.ctx.OMSetBlendState(None, None, u32::MAX);
            c.ctx.DrawInstanced(4, clears as u32, 0, 0);
            if n > clears {
                c.ctx.OMSetBlendState(&c.over, None, u32::MAX);
                c.ctx.DrawInstanced(4, (n - clears) as u32, 0, clears as u32);
            }
        }
        Ok(())
    }
}

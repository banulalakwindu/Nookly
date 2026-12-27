//! What really reached the screen: every frame Windows shows (desktop
//! duplication), and where the island's magenta mark was in it. One row of
//! pixels is looked at; only the mark's place and the time are written.

use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowRect};
use windows::core::*;

use crate::{ISLAND_H, TOP, WIN_H};

/// The mark's middle in a row of BGRA pixels, to a part of a pixel.
fn mark(row: &[u8]) -> Option<f32> {
    let much = |p: &[u8]| (p[0].min(p[2]) as f32 - p[1] as f32).max(0.0);
    let n = row.len() / 4;
    let at = (0..n).find(|&x| much(&row[x * 4..]) > 200.0)?;
    let (mut sum, mut all) = (0.0, 0.0);
    for x in at.saturating_sub(2)..(at + 14).min(n) {
        let m = much(&row[x * 4..]);
        sum += m * (x as f32 + 0.5);
        all += m;
    }
    Some(sum / all)
}

pub fn run(secs: f32, out: &str) -> Result<()> {
    unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1()?;
        // The main screen (it starts at 0, 0) and the GPU it hangs on.
        let mut found = None;
        for i in 0.. {
            let Ok(ad) = f.EnumAdapters1(i) else { break };
            for j in 0.. {
                let Ok(o) = ad.EnumOutputs(j) else { break };
                let r = o.GetDesc()?.DesktopCoordinates;
                if (r.left, r.top) == (0, 0) {
                    found = Some((ad.clone(), o, r));
                }
            }
        }
        let (ad, o, r) = found.ok_or(Error::empty())?;
        let (mut d, mut c) = (None, None);
        D3D11CreateDevice(
            &ad,
            D3D_DRIVER_TYPE_UNKNOWN,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut d),
            None,
            Some(&mut c),
        )?;
        let (d, c) = (d.ok_or(Error::empty())?, c.ok_or(Error::empty())?);
        let dup = o.cast::<IDXGIOutput1>()?.DuplicateOutput(&d)?;
        let w = (r.right - r.left) as u32;
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: 1,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_STAGING,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..Default::default()
        };
        let mut row = None;
        d.CreateTexture2D(&desc, None, Some(&mut row))?;
        let row = row.ok_or(Error::empty())?;

        let h = FindWindowW(w!("NooklyIslandTest"), PCWSTR::null())?;
        let mut wr = Default::default();
        GetWindowRect(h, &mut wr)?;
        let y = wr.top as u32 + ((wr.bottom - wr.top) as f32 * (TOP + ISLAND_H / 2.0) / WIN_H) as u32;

        let (mut freq, mut t0) = (0i64, 0i64);
        QueryPerformanceFrequency(&mut freq)?;
        QueryPerformanceCounter(&mut t0)?;
        let mut csv = String::from("ms,x,merged\n");
        loop {
            let mut now = 0;
            QueryPerformanceCounter(&mut now)?;
            if (now - t0) as f32 / freq as f32 > secs {
                break;
            }
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut res = None;
            match dup.AcquireNextFrame(100, &mut info, &mut res) {
                Ok(()) => {}
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => continue,
                Err(e) => return Err(e),
            }
            if info.LastPresentTime != 0 {
                let tex: ID3D11Texture2D = res.ok_or(Error::empty())?.cast()?;
                let part = D3D11_BOX { left: 0, top: y, front: 0, right: w, bottom: y + 1, back: 1 };
                c.CopySubresourceRegion(&row, 0, 0, 0, 0, &tex, 0, Some(&part));
                let mut m = D3D11_MAPPED_SUBRESOURCE::default();
                c.Map(&row, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
                let px = std::slice::from_raw_parts(m.pData as *const u8, w as usize * 4);
                let x = mark(px);
                c.Unmap(&row, 0);
                if let Some(x) = x {
                    csv += &format!("{:.3},{x:.2},{}\n", (info.LastPresentTime - t0) as f64 * 1000.0 / freq as f64, info.AccumulatedFrames);
                }
            }
            dup.ReleaseFrame()?;
        }
        let _ = std::fs::write(out, csv);
        Ok(())
    }
}

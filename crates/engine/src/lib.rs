//! Turns a wallpaper into dots. Knows nothing about windows: it draws into whatever it is given.
pub mod media;

use dithpaper_core::noise;
use dithpaper_core::sound::{Heard, BARS, PAST};
use dithpaper_core::wallpaper::{Choice, Fit, From, Idle, Kind, Paint, Shape, Source, Wallpaper};
use media::Media;
use std::cell::RefCell;
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Gdi::*;

/// Compiled by `build.rs`.
macro_rules! shader {
    ($name:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".cso"))
    };
}

/// The same rows as `Now` in the shader.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Now {
    grid: [f32; 4],
    source: [f32; 4],
    place: [f32; 4],
    tone: [f32; 4],
    dot: [f32; 4],
    paint: [f32; 4],
    extra: [f32; 4],
    wave: [f32; 4],
    origin: [f32; 4],
    pulse: [f32; 4],
    water: [f32; 4],
    bars: [f32; 4],
    bars2: [f32; 4],
    ring: [f32; 4],
    front: [f32; 4],
    crest: [f32; 4],
    tint: [f32; 4],
    bars_ink: [f32; 4],
    heard: [f32; 4],
    ink: [[f32; 4]; 8],
}

/// A texture and how the shader reads it.
#[derive(Clone)]
pub struct Texture {
    pub tex: ID3D11Texture2D,
    pub view: ID3D11ShaderResourceView,
    pub w: u32,
    pub h: u32,
}

/// Everything that is made once for a graphics card.
pub struct Gpu {
    pub dev: ID3D11Device,
    pub ctx: ID3D11DeviceContext,
    vs: ID3D11VertexShader,
    light: ID3D11PixelShader,
    dots: ID3D11PixelShader,
    now: ID3D11Buffer,
    sampler: ID3D11SamplerState,
    blue: Texture,
    past: Texture,
    loud: Texture,
    blank: Texture,
    letters: RefCell<Vec<(String, Texture)>>,
}

/// One place where a wallpaper is drawn: the cells of the first pass, and how far its movement has got.
#[derive(Default)]
pub struct Canvas {
    cells: Option<(Texture, ID3D11RenderTargetView)>,
    phase: f32,
    swell: f32,
    /// Turns of the waves and of the equaliser.
    turned: (f32, f32),
    last: Option<Instant>,
}

pub fn device() -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    unsafe {
        let mut last = Error::empty();
        for (kind, flags) in [
            (D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT),
            (D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_BGRA_SUPPORT),
            (D3D_DRIVER_TYPE_WARP, D3D11_CREATE_DEVICE_BGRA_SUPPORT),
        ] {
            let (mut dev, mut ctx) = (None, None);
            match D3D11CreateDevice(None, kind, HMODULE::default(), flags, Some(&[D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0]), D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx)) {
                Ok(()) => {
                    if let (Some(d), Some(c)) = (dev, ctx) {
                        // Videos are decoded on threads of Media Foundation.
                        let _ = c.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
                        return Ok((d, c));
                    }
                }
                Err(e) => last = e,
            }
        }
        Err(last)
    }
}

impl Gpu {
    pub fn new() -> Result<Gpu> {
        unsafe {
            let (dev, ctx) = device()?;
            let (mut vs, mut light, mut dots, mut now, mut sampler) = (None, None, None, None, None);
            dev.CreateVertexShader(shader!("whole"), None, Some(&mut vs))?;
            dev.CreatePixelShader(shader!("light"), None, Some(&mut light))?;
            dev.CreatePixelShader(shader!("dots"), None, Some(&mut dots))?;
            let desc = D3D11_BUFFER_DESC { ByteWidth: size_of::<Now>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
            dev.CreateBuffer(&desc, None, Some(&mut now))?;
            let edge = D3D11_TEXTURE_ADDRESS_CLAMP;
            let desc = D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR, AddressU: edge, AddressV: edge, AddressW: edge, MaxLOD: f32::MAX, ..Default::default() };
            dev.CreateSamplerState(&desc, Some(&mut sampler))?;
            let side = noise::SIDE as u32;
            Ok(Gpu {
                blue: texture(&dev, side, side, DXGI_FORMAT_R8_UNORM, Some(&noise::blue()), 1)?,
                past: texture(&dev, PAST as u32, 1, DXGI_FORMAT_R32G32B32A32_FLOAT, None, 16)?,
                loud: texture(&dev, BARS as u32, 1, DXGI_FORMAT_R32_FLOAT, None, 4)?,
                blank: texture(&dev, 1, 1, DXGI_FORMAT_B8G8R8A8_UNORM, Some(&[0; 4]), 4)?,
                vs: vs.ok_or(E_FAIL)?,
                light: light.ok_or(E_FAIL)?,
                dots: dots.ok_or(E_FAIL)?,
                now: now.ok_or(E_FAIL)?,
                sampler: sampler.ok_or(E_FAIL)?,
                letters: Default::default(),
                dev,
                ctx,
            })
        }
    }
    pub fn lost(&self) -> bool {
        unsafe { self.dev.GetDeviceRemovedReason().is_err() }
    }
    /// A picture with all its smaller sizes. Pixels are premultiplied BGRA.
    pub fn picture(&self, w: u32, h: u32, bgra: &[u8]) -> Result<Texture> {
        let t = made(&self.dev, &drawable(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, true), w, h)?;
        self.refresh(&t, bgra);
        Ok(t)
    }
    /// The next frame of a picture that moves.
    pub fn refresh(&self, t: &Texture, bgra: &[u8]) {
        if bgra.len() < (t.w * t.h * 4) as usize {
            return;
        }
        unsafe {
            self.ctx.UpdateSubresource(&t.tex, 0, None, bgra.as_ptr() as _, t.w * 4, 0);
            self.ctx.GenerateMips(&t.view);
        }
    }
    /// Something to draw into that can be shown afterwards.
    pub fn target(&self, w: u32, h: u32) -> Result<(Texture, ID3D11RenderTargetView)> {
        let t = made(&self.dev, &drawable(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, false), w, h)?;
        let v = self.view(&t.tex)?;
        Ok((t, v))
    }
    pub fn view(&self, t: &ID3D11Texture2D) -> Result<ID3D11RenderTargetView> {
        unsafe {
            let mut v = None;
            self.dev.CreateRenderTargetView(t, None, Some(&mut v))?;
            v.ok_or(E_FAIL.into())
        }
    }
    /// The pixels of a texture, as BGRA.
    pub fn read(&self, t: &Texture) -> Result<Vec<u8>> {
        unsafe {
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            t.tex.GetDesc(&mut desc);
            (desc.Usage, desc.BindFlags, desc.CPUAccessFlags, desc.MiscFlags) = (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32, 0);
            let mut copy = None;
            self.dev.CreateTexture2D(&desc, None, Some(&mut copy))?;
            let copy = copy.ok_or(E_FAIL)?;
            self.ctx.CopyResource(&copy, &t.tex);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let mut out = Vec::with_capacity((t.w * t.h * 4) as usize);
            for y in 0..t.h as usize {
                out.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), t.w as usize * 4));
            }
            self.ctx.Unmap(&copy, 0);
            Ok(out)
        }
    }
    fn letters(&self, ramp: &str) -> Result<Texture> {
        let mut all = self.letters.borrow_mut();
        if let Some((_, t)) = all.iter().find(|(r, _)| r == ramp) {
            return Ok(t.clone());
        }
        if all.len() > 8 {
            all.remove(0);
        }
        let (w, h, px) = draw_letters(ramp)?;
        let t = texture(&self.dev, w, h, DXGI_FORMAT_R8_UNORM, Some(&px), 1)?;
        all.push((ramp.into(), t.clone()));
        Ok(t)
    }

    /// Draw `w` into `to`, which is `width`×`height` pixels. `shrink` makes cells smaller for a small preview.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, c: &mut Canvas, to: &ID3D11RenderTargetView, (width, height): (u32, u32), w: &Wallpaper, m: &Media, heard: &Heard, shrink: f32, now: Instant) -> Result<()> {
        let cell = (w.look.cell * shrink).round().max(1.0);
        let (gw, gh) = ((width as f32 / cell).ceil() as u32, (height as f32 / cell).ceil() as u32);
        if c.cells.as_ref().is_none_or(|(t, _)| (t.w, t.h) != (gw, gh)) {
            c.cells = Some(self.cells(gw, gh)?);
        }
        let dt = c.last.replace(now).map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f32().min(0.1));
        let drift: f32 = if w.motion.idle == Idle::Drift { 1.0 } else { 0.0 };
        let loud = heard.now[3];
        // Standing still means standing still: without music only a scene that drifts goes on.
        let go = drift.max((loud * 4.0).min(1.0));
        c.phase += dt * w.motion.speed * (go + loud * w.motion.push * 4.0);
        c.swell += dt * w.water.speed * (go + loud * w.motion.push);
        let turn = |t: f32, spin: f32| (t + dt * spin * 0.25 * (go + loud * 2.0)) % 2.0;
        c.turned = (turn(c.turned.0, w.waves.spin), turn(c.turned.1, w.bars.spin));
        let Some((cells, cells_to)) = &c.cells else { return Ok(()) };

        let l = &w.look;
        let shape = l.shape.index() as f32;
        let letters = if l.shape == Shape::Letters { Some(self.letters(&l.letters)?) } else { None };
        let pic = m.texture().unwrap_or(&self.blank);
        let scene = if let Source::Scene(s) = w.source { s as i32 as f32 } else { 0.0 };
        let on = |b: bool| if b { 1.0 } else { 0.0 };
        let with = |c: dithpaper_core::wallpaper::Ink, a: f32| [c.0.r, c.0.g, c.0.b, a];
        let (v, b) = (&w.waves, &w.bars);
        let mut n = Now {
            grid: [width as f32 / cell, height as f32 / cell, cell, 0.0],
            source: [pic.w as f32, pic.h as f32, scene, l.soften],
            place: [l.zoom, l.x, l.y, on(l.fit == Fit::Contain)],
            tone: [l.brightness, l.contrast, 1.0 / l.gamma, l.saturation],
            dot: [shape, l.pattern.index() as f32, l.spread, l.gap],
            paint: [on(l.paint == Paint::Original), l.levels, l.palette.len() as f32, l.glow],
            extra: [l.vignette, c.phase, now.saturating_duration_since(*START).as_secs_f32() % 4096.0, on(l.invert)],
            wave: [if w.waves.on { w.waves.amount } else { 0.0 }, w.waves.width, dithpaper_core::sound::RATE / w.waves.speed, w.waves.reach],
            origin: [if w.waves.from == From::Centre { 0.0 } else { w.waves.from.index() as f32 }, w.waves.x, w.waves.y, 0.0],
            pulse: [0.0, 0.0, 0.0, l.letters.chars().count() as f32],
            water: [if w.water.on { w.water.amount } else { 0.0 }, w.water.scale, c.swell, drift * 0.35],
            bars: [w.bars.edge.index() as f32, w.bars.count.round(), w.bars.height, w.bars.gap],
            bars2: [if b.on { b.strength } else { 0.0 }, on(b.mirror), b.style.index() as f32, on(b.own)],
            ring: [b.radius, b.x, b.y, c.turned.1],
            front: [v.form.index() as f32, v.points.round(), v.depth, v.turn + c.turned.0],
            crest: [v.twist, v.line, v.rings.round(), v.gap],
            tint: with(v.colour, if v.on { v.tint } else { 0.0 }),
            bars_ink: with(b.colour, if v.on { v.bend } else { 0.0 }),
            heard: heard.now,
            ink: [[0.0; 4]; 8],
        };
        if w.pulse.on {
            n.pulse[..3].copy_from_slice(&[w.pulse.bass, w.pulse.sparkle, w.pulse.zoom]);
        }
        for (i, c) in n.ink.iter_mut().zip(&l.palette) {
            *i = [c.0.r, c.0.g, c.0.b, 1.0];
        }
        unsafe {
            let x = &self.ctx;
            x.UpdateSubresource(&self.now, 0, None, &n as *const _ as _, 0, 0);
            x.UpdateSubresource(&self.past.tex, 0, None, heard.past.as_ptr() as _, (PAST * 16) as u32, 0);
            x.UpdateSubresource(&self.loud.tex, 0, None, heard.bars.as_ptr() as _, (BARS * 4) as u32, 0);
            x.IASetInputLayout(None);
            x.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            x.VSSetShader(&self.vs, None);
            x.PSSetConstantBuffers(0, Some(&[Some(self.now.clone())]));
            x.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            // The cells of the last frame may still be bound for reading.
            x.PSSetShaderResources(5, Some(&[None]));
            let pass = |to: &ID3D11RenderTargetView, w: u32, h: u32, ps: &ID3D11PixelShader| {
                x.OMSetRenderTargets(Some(&[Some(to.clone())]), None);
                x.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w as f32, Height: h as f32, MaxDepth: 1.0, ..Default::default() }]));
                x.PSSetShader(ps, None);
                x.Draw(3, 0);
            };
            x.PSSetShaderResources(0, Some(&[Some(pic.view.clone()), Some(self.blue.view.clone()), Some(self.past.view.clone()), Some(self.loud.view.clone()), letters.map(|t| t.view)]));
            pass(cells_to, gw, gh, &self.light);
            x.OMSetRenderTargets(None, None);
            if l.glow > 0.0 {
                x.GenerateMips(&cells.view);
            }
            x.PSSetShaderResources(5, Some(&[Some(cells.view.clone())]));
            pass(to, width, height, &self.dots);
            x.PSSetShaderResources(5, Some(&[None]));
            x.OMSetRenderTargets(None, None);
        }
        Ok(())
    }
    fn cells(&self, w: u32, h: u32) -> Result<(Texture, ID3D11RenderTargetView)> {
        let t = made(&self.dev, &drawable(w, h, DXGI_FORMAT_R16G16B16A16_FLOAT, true), w, h)?;
        let v = self.view(&t.tex)?;
        Ok((t, v))
    }
}

impl Canvas {
    /// Go on from here after a rest, without a jump.
    pub fn rest(&mut self) {
        self.last = None;
    }
    /// Start at a certain moment, for pictures that should not all look alike.
    pub fn at(phase: f32) -> Canvas {
        Canvas { phase, ..Default::default() }
    }
}

/// Whether anything would look different in the next frame.
pub fn moves(w: &Wallpaper, heard: &Heard) -> bool {
    w.restless() || !heard.silent() && (w.waves.on || w.pulse.on || w.water.on || w.bars.on || w.source.kind() != Kind::Picture)
}

/// What the seconds of the shader are counted from.
static START: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);

/// A texture that is drawn into and read, with all its smaller sizes if they are wanted.
fn drawable(w: u32, h: u32, format: DXGI_FORMAT, smaller: bool) -> D3D11_TEXTURE2D_DESC {
    D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: if smaller { 0 } else { 1 },
        ArraySize: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
        MiscFlags: if smaller { D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32 } else { 0 },
        ..Default::default()
    }
}
fn made(dev: &ID3D11Device, desc: &D3D11_TEXTURE2D_DESC, w: u32, h: u32) -> Result<Texture> {
    unsafe {
        let (mut t, mut v) = (None, None);
        dev.CreateTexture2D(desc, None, Some(&mut t))?;
        let t: ID3D11Texture2D = t.ok_or(E_FAIL)?;
        dev.CreateShaderResourceView(&t, None, Some(&mut v))?;
        Ok(Texture { tex: t, view: v.ok_or(E_FAIL)?, w, h })
    }
}
fn texture(dev: &ID3D11Device, w: u32, h: u32, format: DXGI_FORMAT, px: Option<&[u8]>, each: u32) -> Result<Texture> {
    unsafe {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            ..Default::default()
        };
        let zero = vec![0; if px.is_none() { (w * h * each) as usize } else { 0 }];
        let data = D3D11_SUBRESOURCE_DATA { pSysMem: px.unwrap_or(&zero).as_ptr() as _, SysMemPitch: w * each, SysMemSlicePitch: 0 };
        let (mut t, mut v) = (None, None);
        dev.CreateTexture2D(&desc, Some(&data), Some(&mut t))?;
        let t: ID3D11Texture2D = t.ok_or(E_FAIL)?;
        dev.CreateShaderResourceView(&t, None, Some(&mut v))?;
        Ok(Texture { tex: t, view: v.ok_or(E_FAIL)?, w, h })
    }
}

/// All letters of a ramp side by side, each in a square, white on black.
fn draw_letters(ramp: &str) -> Result<(u32, u32, Vec<u8>)> {
    const SIDE: i32 = 48;
    let all: Vec<char> = ramp.chars().collect();
    let (w, h) = (SIDE * all.len() as i32, SIDE);
    unsafe {
        let dc = CreateCompatibleDC(None);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut px = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut px, None, 0)?;
        let was = SelectObject(dc, bmp.into());
        let font = CreateFontW(-46, 0, 0, 0, 700, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Consolas"));
        let old = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0xffffff));
        for (i, c) in all.iter().enumerate() {
            let mut buf = [0u16; 2];
            let mut t = c.encode_utf16(&mut buf).to_vec();
            let mut r = RECT { left: i as i32 * SIDE, top: 0, right: (i as i32 + 1) * SIDE, bottom: SIDE };
            DrawTextW(dc, &mut t, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        }
        let _ = GdiFlush();
        let out = std::slice::from_raw_parts(px as *const u8, (w * h * 4) as usize).iter().skip(1).step_by(4).copied().collect();
        SelectObject(dc, old);
        SelectObject(dc, was);
        let _ = DeleteObject(font.into());
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        Ok((w as u32, h as u32, out))
    }
}

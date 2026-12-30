//! What a wallpaper is made from: nothing, a picture, a GIF or a video.
use crate::{Gpu, Texture};
use dithpaper_core::wallpaper::{kind_of, Kind};
use std::path::Path;
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::*;
use windows::Win32::System::Com::*;

/// Pictures are read no larger than this. Cells are bigger than pixels, so more would never be seen.
const MOST: u32 = 2560;
/// A GIF is unpacked frame by frame; this keeps that cheap.
const MOST_GIF: u32 = 1280;

/// Premultiplied BGRA.
#[derive(Clone)]
pub struct Pixels {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
}

#[derive(Default)]
pub enum Media {
    #[default]
    None,
    Picture(Texture),
    Gif(Box<Gif>),
    Video(Box<Video>),
}

/// Read from the disk on another thread; the rest needs the graphics card.
pub enum Loaded {
    None,
    Picture(Pixels),
    /// Opened where it is played.
    Moving(String, Kind),
}

pub fn load(path: Option<&Path>, most: u32) -> Result<Loaded> {
    let Some(p) = path else { return Ok(Loaded::None) };
    let name = p.to_string_lossy().into_owned();
    if !p.is_file() {
        return Err(ERROR_FILE_NOT_FOUND.into());
    }
    match kind_of(&name) {
        Some(k @ (Kind::Gif | Kind::Video)) => Ok(Loaded::Moving(name, k)),
        _ => Ok(Loaded::Picture(picture(&name, most.min(MOST))?)),
    }
}

impl Media {
    pub fn open(gpu: &Gpu, l: Loaded) -> Result<Media> {
        Ok(match l {
            Loaded::None => Media::None,
            Loaded::Picture(p) => Media::Picture(gpu.picture(p.w, p.h, &p.bgra)?),
            Loaded::Moving(path, Kind::Gif) => Media::Gif(Box::new(Gif::open(gpu, &path)?)),
            Loaded::Moving(path, _) => Media::Video(Box::new(Video::open(gpu, &path)?)),
        })
    }
    pub fn texture(&self) -> Option<&Texture> {
        match self {
            Media::None => None,
            Media::Picture(t) => Some(t),
            Media::Gif(g) => Some(&g.to),
            Media::Video(v) => v.to.as_ref().map(|t| &t.0),
        }
    }
    /// Go on to the frame that is due. `playing` is false while it should stand still. Returns whether there is a new one.
    pub fn step(&mut self, gpu: &Gpu, now: Instant, playing: bool, rate: f32) -> bool {
        match self {
            Media::Gif(g) => g.step(gpu, now, playing, rate),
            Media::Video(v) => v.step(gpu, playing, rate),
            _ => false,
        }
    }
}

fn wic() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}
/// The most pixels one picture may have. A file of a few bytes can claim to be any size.
const MOST_PIXELS: u64 = 128 << 20;

fn unpack(f: &IWICImagingFactory, src: &IWICBitmapSource, most: u32) -> Result<Pixels> {
    unsafe {
        let (mut w, mut h) = (0, 0);
        src.GetSize(&mut w, &mut h)?;
        if w == 0 || h == 0 {
            return Err(E_FAIL.into());
        }
        let mut src = src.clone();
        if w.max(h) > most {
            let k = most as f64 / w.max(h) as f64;
            (w, h) = (((w as f64 * k) as u32).max(1), ((h as f64 * k) as u32).max(1));
            let s = f.CreateBitmapScaler()?;
            s.Initialize(&src, w, h, WICBitmapInterpolationModeFant)?;
            src = s.cast()?;
        }
        if w as u64 * h as u64 > MOST_PIXELS {
            return Err(E_OUTOFMEMORY.into());
        }
        let c = f.CreateFormatConverter()?;
        c.Initialize(&src, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut bgra = vec![0; (w * h * 4) as usize];
        c.CopyPixels(std::ptr::null(), w * 4, &mut bgra)?;
        Ok(Pixels { w, h, bgra })
    }
}
/// Read a picture, the way the camera was held.
pub fn picture(path: &str, most: u32) -> Result<Pixels> {
    unsafe {
        let f = wic()?;
        let d = f.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let frame = d.GetFrame(0)?;
        let turned = frame.GetMetadataQueryReader().ok().and_then(|m| number(&m, w!("/app1/ifd/{ushort=274}")));
        let turn = match turned {
            Some(3) => WICBitmapTransformRotate180,
            Some(6) => WICBitmapTransformRotate90,
            Some(8) => WICBitmapTransformRotate270,
            _ => return unpack(&f, &frame.cast()?, most),
        };
        // Turning reads the picture in any order, so it is unpacked before.
        let flat = f.CreateBitmapFromSource(&frame, WICBitmapCacheOnLoad)?;
        let r = f.CreateBitmapFlipRotator()?;
        r.Initialize(&flat, turn)?;
        unpack(&f, &r.cast()?, most)
    }
}
/// A picture that is part of the program.
pub fn decode(bytes: &[u8]) -> Result<Pixels> {
    unsafe {
        let f = wic()?;
        let s = f.CreateStream()?;
        s.InitializeFromMemory(bytes)?;
        let d = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        unpack(&f, &d.GetFrame(0)?.cast()?, MOST)
    }
}
pub fn save_png(path: &Path, p: &Pixels) -> Result<()> {
    unsafe {
        let f = wic()?;
        let s = f.CreateStream()?;
        s.InitializeFromFilename(&HSTRING::from(path.as_os_str()), GENERIC_WRITE.0)?;
        let e = f.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        e.Initialize(&s, WICBitmapEncoderNoCache)?;
        let mut fr = None;
        e.CreateNewFrame(&mut fr, std::ptr::null_mut())?;
        let fr = fr.ok_or(Error::from(E_FAIL))?;
        fr.Initialize(None)?;
        fr.SetSize(p.w, p.h)?;
        let mut fmt = GUID_WICPixelFormat24bppBGR;
        fr.SetPixelFormat(&mut fmt)?;
        let bmp = f.CreateBitmapFromMemory(p.w, p.h, &GUID_WICPixelFormat32bppBGR, p.w * 4, &p.bgra)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&bmp, &fmt, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        fr.WriteSource(&c, std::ptr::null())?;
        fr.Commit()?;
        e.Commit()
    }
}
fn number(m: &IWICMetadataQueryReader, name: PCWSTR) -> Option<u32> {
    unsafe {
        let mut v = PROPVARIANT::default();
        m.GetMetadataByName(name, &mut v).ok()?;
        PropVariantToUInt32(&v).ok()
    }
}

/// An animated GIF. Only the frame that is seen is in memory.
pub struct Gif {
    wic: IWICImagingFactory,
    file: IWICBitmapDecoder,
    frames: u32,
    next: u32,
    /// The whole picture, which a frame changes a part of.
    page: Vec<u8>,
    w: u32,
    h: u32,
    /// What is to be done with the last frame before the next: its place, or the page as it was.
    after: After,
    /// How long the frame that is seen stays.
    stay: Duration,
    spent: Duration,
    last: Option<Instant>,
    to: Texture,
    small: Option<(u32, u32)>,
}
enum After {
    Leave,
    Clear([u32; 4]),
    Restore(Vec<u8>),
}
impl Gif {
    fn open(gpu: &Gpu, path: &str) -> Result<Gif> {
        unsafe {
            let wic = wic()?;
            let file = wic.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
            let m = file.GetMetadataQueryReader()?;
            let (mut w, mut h) = (number(&m, w!("/logscrdesc/Width")).unwrap_or(0), number(&m, w!("/logscrdesc/Height")).unwrap_or(0));
            if w == 0 || h == 0 {
                file.GetFrame(0)?.GetSize(&mut w, &mut h)?;
            }
            if w == 0 || h == 0 || w as u64 * h as u64 > MOST_PIXELS / 8 {
                return Err(E_FAIL.into());
            }
            let small = (w.max(h) > MOST_GIF).then(|| (w * MOST_GIF / w.max(h), h * MOST_GIF / w.max(h)));
            let (tw, th) = small.unwrap_or((w, h));
            let page = vec![0; (w * h * 4) as usize];
            let to = gpu.picture(tw.max(1), th.max(1), &vec![0; (tw.max(1) * th.max(1) * 4) as usize])?;
            let frames = file.GetFrameCount()?;
            let mut g = Gif { wic, file, frames, next: 0, page, w, h, after: After::Leave, stay: Duration::ZERO, spent: Duration::ZERO, last: None, to, small };
            g.frame()?;
            g.show(gpu)?;
            Ok(g)
        }
    }
    /// Put the next frame on the page.
    fn frame(&mut self) -> Result<()> {
        unsafe {
            if self.next == 0 {
                self.page.fill(0);
                self.after = After::Leave;
            }
            let row = (self.w * 4) as usize;
            match std::mem::replace(&mut self.after, After::Leave) {
                After::Leave => {}
                After::Restore(p) => self.page = p,
                After::Clear([x, y, w, h]) => {
                    for l in y..y + h {
                        let at = l as usize * row + (x * 4) as usize;
                        self.page[at..at + (w * 4) as usize].fill(0);
                    }
                }
            }
            let f = self.file.GetFrame(self.next)?;
            let m = f.GetMetadataQueryReader()?;
            let get = |n| number(&m, n).unwrap_or(0);
            let (x, y) = (get(w!("/imgdesc/Left")).min(self.w), get(w!("/imgdesc/Top")).min(self.h));
            // Programs that show GIFs agree on this for frames that claim to take no time.
            let ms = match get(w!("/grctlext/Delay")) * 10 {
                0..=10 => 100,
                t => t,
            };
            self.stay = Duration::from_millis(ms as u64);
            let p = unpack(&self.wic, &f.cast()?, u32::MAX)?;
            let (w, h) = (p.w.min(self.w - x), p.h.min(self.h - y));
            self.after = match get(w!("/grctlext/Disposal")) {
                2 => After::Clear([x, y, w, h]),
                3 => After::Restore(self.page.clone()),
                _ => After::Leave,
            };
            for l in 0..h {
                let (from, to) = ((l * p.w * 4) as usize, (y + l) as usize * row + (x * 4) as usize);
                for i in (0..(w * 4) as usize).step_by(4) {
                    if p.bgra[from + i + 3] > 127 {
                        self.page[to + i..to + i + 4].copy_from_slice(&p.bgra[from + i..from + i + 4]);
                    }
                }
            }
            self.next = (self.next + 1) % self.frames.max(1);
            Ok(())
        }
    }
    fn show(&self, gpu: &Gpu) -> Result<()> {
        match self.small {
            None => gpu.refresh(&self.to, &self.page),
            Some((w, h)) => unsafe {
                let b = self.wic.CreateBitmapFromMemory(self.w, self.h, &GUID_WICPixelFormat32bppPBGRA, self.w * 4, &self.page)?;
                let s = self.wic.CreateBitmapScaler()?;
                s.Initialize(&b, w, h, WICBitmapInterpolationModeLinear)?;
                let mut px = vec![0; (w * h * 4) as usize];
                s.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
                gpu.refresh(&self.to, &px);
            },
        }
        Ok(())
    }
    fn step(&mut self, gpu: &Gpu, now: Instant, playing: bool, rate: f32) -> bool {
        let gone = self.last.replace(now).map_or(Duration::ZERO, |l| now.saturating_duration_since(l));
        if !playing || self.frames < 2 {
            return false;
        }
        self.spent += gone.min(Duration::from_millis(250)).mul_f32(rate);
        let mut news = false;
        // Behind by several frames after a hitch: each of them changes the page, but only the last is shown.
        for _ in 0..8 {
            if self.spent < self.stay {
                break;
            }
            self.spent -= self.stay;
            if self.frame().is_err() {
                self.next = 0;
                self.spent = Duration::ZERO;
                break;
            }
            news = true;
        }
        news && self.show(gpu).is_ok()
    }
}

/// A video, without its sound, over and over.
pub struct Video {
    engine: IMFMediaEngineEx,
    /// The texture the shader reads, and the one Media Foundation writes to.
    to: Option<(Texture, Texture)>,
    playing: bool,
    rate: f32,
    first: bool,
}

#[implement(IMFMediaEngineNotify)]
struct Listener;
impl IMFMediaEngineNotify_Impl for Listener_Impl {
    fn EventNotify(&self, _: u32, _: usize, _: u32) -> Result<()> {
        Ok(())
    }
}

impl Video {
    fn open(gpu: &Gpu, path: &str) -> Result<Video> {
        static STARTED: LazyLock<bool> = LazyLock::new(|| unsafe { MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET).is_ok() });
        unsafe {
            if !*STARTED {
                return Err(E_FAIL.into());
            }
            let (mut token, mut manager) = (0, None);
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.ok_or(E_FAIL)?;
            manager.ResetDevice(&gpu.dev, token)?;
            let mut a = None;
            MFCreateAttributes(&mut a, 3)?;
            let a = a.ok_or(E_FAIL)?;
            a.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &manager)?;
            a.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &IMFMediaEngineNotify::from(Listener))?;
            a.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
            let factory: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_ALL)?;
            // Without a sound track nothing of the video is heard by our own ear either.
            let engine: IMFMediaEngineEx = factory.CreateInstance(MF_MEDIA_ENGINE_FORCEMUTE.0 as u32, &a)?.cast()?;
            engine.SetMuted(true)?;
            engine.SetLoop(true)?;
            engine.SetSource(&BSTR::from(path))?;
            Ok(Video { engine, to: None, playing: false, rate: 1.0, first: true })
        }
    }
    fn step(&mut self, gpu: &Gpu, playing: bool, rate: f32) -> bool {
        unsafe {
            if self.rate != rate && self.engine.SetPlaybackRate(rate as f64).is_ok() {
                self.rate = rate;
            }
            if self.playing != playing {
                self.playing = playing;
                let _ = if playing { self.engine.Play() } else { self.engine.Pause() };
            }
            if self.engine.GetReadyState() < MF_MEDIA_ENGINE_READY_HAVE_CURRENT_DATA.0 as u16 {
                return false;
            }
            // The first frame is wanted also when it does not play.
            if self.engine.OnVideoStreamTick().is_err() && !self.first {
                return false;
            }
            self.frame(gpu).is_ok()
        }
    }
    /// Whether the first frame is still to come.
    pub fn waiting(&self) -> bool {
        self.first && unsafe { self.engine.GetError().is_err() }
    }
    fn frame(&mut self, gpu: &Gpu) -> Result<()> {
        unsafe {
            if self.to.is_none() {
                let (mut w, mut h) = (0, 0);
                self.engine.GetNativeVideoSize(Some(&mut w), Some(&mut h))?;
                let k = (1920.0 / w.max(h).max(1) as f32).min(1.0);
                let (w, h) = (((w as f32 * k) as u32).max(2), ((h as f32 * k) as u32).max(2));
                self.to = Some((gpu.picture(w, h, &vec![0; (w * h * 4) as usize])?, gpu.target(w, h)?.0));
            }
            let Some((shown, raw)) = &self.to else { return Err(E_FAIL.into()) };
            let r = RECT { left: 0, top: 0, right: raw.w as i32, bottom: raw.h as i32 };
            self.engine.TransferVideoFrame(&raw.tex, None, &r, Some(&MFARGB { rgbAlpha: 255, ..Default::default() }))?;
            gpu.ctx.CopySubresourceRegion(&shown.tex, 0, 0, 0, 0, &raw.tex, 0, None);
            gpu.ctx.GenerateMips(&shown.view);
            self.first = false;
            Ok(())
        }
    }
}
impl Drop for Video {
    fn drop(&mut self) {
        let _ = unsafe { self.engine.Shutdown() };
    }
}

//! The small live wallpapers in the window: each has a texture of its own that is only drawn again when it would change.
use dithpaper_core::library::Library;
use dithpaper_core::sound::Heard;
use dithpaper_core::wallpaper::{Source, Wallpaper};
use dithpaper_engine::media::{self, Loaded, Media};
use dithpaper_engine::{moves, Canvas, Gpu, Texture};
use dithpaper_platform::util::thread;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Instant;
use windows::core::Result;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::Graphics::Direct3D11::ID3D11RenderTargetView;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

/// Tells the window that something has been read.
pub const READ: u32 = WM_APP + 2;

struct Pic {
    canvas: Canvas,
    to: Option<(Texture, ID3D11RenderTargetView)>,
    media: Media,
    source: Source,
    /// How it was drawn last.
    drawn: Option<Wallpaper>,
    loud: bool,
    used: Instant,
}

pub struct Pics {
    all: HashMap<String, Pic>,
    send: Sender<(String, Source, Result<Loaded>)>,
    inbox: Receiver<(String, Source, Result<Loaded>)>,
    window: isize,
    pub logo: Option<std::rc::Rc<dithpaper_paint::Bitmap>>,
    /// Something in sight goes on moving.
    pub busy: bool,
}

impl Pics {
    pub fn new(window: isize) -> Pics {
        let (send, inbox) = channel();
        let logo = media::decode(include_bytes!("../res/logo.png")).ok().map(|p| dithpaper_paint::Bitmap::new(p.w, p.h, p.bgra));
        Pics { all: HashMap::new(), send, inbox, window, logo, busy: false }
    }
    /// Take what has been read in the meantime.
    pub fn collect(&mut self, gpu: &Gpu) -> bool {
        let mut any = false;
        while let Ok((key, source, l)) = self.inbox.try_recv() {
            if let Some(p) = self.all.get_mut(&key).filter(|p| p.source == source) {
                p.media = l.and_then(|l| Media::open(gpu, l)).unwrap_or_default();
                p.drawn = None;
                any = true;
            }
        }
        any
    }
    /// What nobody has looked at for a while gives its memory back.
    pub fn trim(&mut self, now: Instant) {
        self.all.retain(|_, p| now.saturating_duration_since(p.used).as_secs() < 20);
    }
    /// The picture of a wallpaper at `w`×`h` pixels. `screen` is how wide the screen is that it is meant for.
    #[allow(clippy::too_many_arguments)]
    pub fn get(&mut self, gpu: &Gpu, lib: &Library, key: &str, wp: &Wallpaper, (w, h): (u32, u32), screen: f32, heard: &Heard, now: Instant) -> Option<Texture> {
        if !self.all.contains_key(key) {
            self.all.insert(key.into(), Pic { canvas: Canvas::at(6.0), to: None, media: Media::None, source: Source::default(), drawn: None, loud: false, used: now });
        }
        let p = self.all.get_mut(key)?;
        p.used = now;
        if p.source != wp.source {
            p.source = wp.source.clone();
            p.media = Media::None;
            p.drawn = None;
            if let Some(path) = lib.path(wp) {
                let (send, key, source, window) = (self.send.clone(), key.to_string(), wp.source.clone(), self.window);
                let most = if key.starts_with("big") { 1920 } else { 720 };
                thread("picture", move || {
                    let _ = send.send((key, source, media::load(Some(&path), most)));
                    unsafe {
                        let _ = PostMessageW(Some(dithpaper_platform::util::hwnd(window)), READ, WPARAM(0), LPARAM(0));
                    }
                });
            }
        }
        if p.to.as_ref().is_none_or(|(t, _)| (t.w, t.h) != (w, h)) {
            p.to = Some(gpu.target(w, h).ok()?);
            p.drawn = None;
        }
        let music = !heard.silent();
        let news = p.media.step(gpu, now, music || wp.motion.play_in_silence, wp.motion.rate);
        let moving = moves(wp, heard);
        let waiting = matches!(&p.media, Media::Video(v) if v.waiting());
        self.busy |= moving || waiting;
        let (t, to) = p.to.as_ref()?;
        if moving || news || p.loud || p.drawn.as_ref() != Some(wp) {
            // As small as it would be on the screen, but no smaller than what can be seen as dots.
            let shrink = (w as f32 / screen).max(2.0 / wp.look.cell).min(1.0);
            gpu.draw(&mut p.canvas, to, (w, h), wp, &p.media, heard, shrink, now).ok()?;
            p.drawn = Some(wp.clone());
        } else {
            p.canvas.rest();
        }
        p.loud = moving;
        Some(t.clone())
    }
}

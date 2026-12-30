//! The thread that draws the desktop. It has a graphics device of its own, so an open window never makes it stutter.
//!
//! Its windows are children of one that belongs to Explorer, and Windows ties the queues of both threads together. So this
//! one never waits for anything without taking messages at the same time.
use dithpaper_core::config::{Config, Pause};
use dithpaper_core::wallpaper::Wallpaper;
use dithpaper_engine::media::{self, Loaded, Media};
use dithpaper_engine::{moves, Canvas, Gpu};
use dithpaper_platform::desktop::{self, Host, Watch};
use dithpaper_platform::ear::{Sound, WALL};
use dithpaper_platform::screens::{covered, Over, Screen};
use dithpaper_platform::util;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// What one screen shows.
#[derive(Clone)]
pub struct Show {
    pub screen: Screen,
    pub w: Wallpaper,
    pub file: Option<PathBuf>,
}
/// The thread has closed its windows.
pub static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
enum Order {
    Show(Vec<Show>),
    Settings(Box<Config>),
    /// Nobody can see it: the session is locked, the screens are off, or somebody said so.
    Rest(bool),
    /// Explorer has started again.
    Again,
    Loaded(String, u64, Result<Loaded>),
    Quit,
}

/// Wakes the thread from any other one.
#[derive(Clone, Copy)]
struct Bell(isize);
impl Bell {
    fn ring(self) {
        unsafe {
            let _ = SetEvent(HANDLE(self.0 as _));
        }
    }
}

#[derive(Clone)]
pub struct Wall {
    orders: Sender<Order>,
    bell: Bell,
}
impl Wall {
    pub fn start(cfg: &Config) -> Result<(Wall, Arc<Sound>)> {
        let bell = Bell(unsafe { CreateEventW(None, false, false, None)? }.0 as isize);
        let sound = Sound::start(cfg, move || bell.ring());
        let (orders, inbox) = channel();
        let wall = Wall { orders, bell };
        let (me, ear, cfg) = (wall.clone(), sound.clone(), cfg.clone());
        util::thread("wall", move || Desk::new(me, inbox, ear, cfg).run());
        Ok((wall, sound))
    }
    fn send(&self, o: Order) {
        let _ = self.orders.send(o);
        self.bell.ring();
    }
    pub fn show(&self, all: Vec<Show>) {
        self.send(Order::Show(all));
    }
    pub fn settings(&self, c: &Config) {
        self.send(Order::Settings(Box::new(c.clone())));
    }
    pub fn rest(&self, yes: bool) {
        self.send(Order::Rest(yes));
    }
    pub fn again(&self) {
        self.send(Order::Again);
    }
    pub fn quit(&self) {
        self.send(Order::Quit);
    }
}

/// When the next frame is due. Whatever else wakes the thread must neither draw one nor put it off, or the picture stutters.
struct Pace {
    /// `None`: nothing moves, and the next thing that happens may be a reason to draw.
    wait: Option<Duration>,
    due: Instant,
}
impl Pace {
    fn draws(&self, news: bool, now: Instant) -> bool {
        news || self.wait.is_none() || now >= self.due
    }
    /// A frame was begun at `began`, and the one after it is wanted `wait` later.
    fn next(&mut self, wait: Option<Duration>, news: bool, began: Instant, now: Instant) {
        let on_time = !news && self.wait.is_some();
        // Counted from when it was due, so that the time it took to draw does not add up.
        self.due = (if on_time { self.due } else { began } + wait.unwrap_or_default()).max(now);
        self.wait = wait;
    }
}

/// One screen.
struct View {
    show: Show,
    window: Option<(HWND, IDXGISwapChain1)>,
    canvas: Canvas,
    media: Media,
    /// Which picture is wanted; answers for an older one are thrown away.
    wanted: u64,
    /// Something changed that has not been drawn yet.
    stale: bool,
    over: Over,
}

struct Desk {
    me: Wall,
    inbox: Receiver<Order>,
    sound: Arc<Sound>,
    cfg: Config,
    gpu: Option<Gpu>,
    host: Option<(Host, Watch)>,
    views: Vec<View>,
    rest: bool,
    battery: bool,
    looked: Option<Instant>,
    next: u64,
}

impl Desk {
    fn new(me: Wall, inbox: Receiver<Order>, sound: Arc<Sound>, cfg: Config) -> Desk {
        Desk { me, inbox, sound, cfg, gpu: None, host: None, views: vec![], rest: false, battery: false, looked: None, next: 0 }
    }

    fn run(mut self) {
        let timer = unsafe { CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0) };
        let mut pace = Pace { wait: None, due: Instant::now() };
        loop {
            unsafe {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
            }
            if Watch::moved() {
                self.settle();
            }
            let mut news = false;
            while let Ok(o) = self.inbox.try_recv() {
                news = true;
                if matches!(o, Order::Quit) {
                    for v in self.views.drain(..) {
                        close(v.window);
                    }
                    DONE.store(true, std::sync::atomic::Ordering::SeqCst);
                    return;
                }
                self.order(o);
            }
            let began = Instant::now();
            if pace.draws(news, began) {
                let wait = self.frame();
                pace.next(wait, news, began, Instant::now());
            }
            let left = pace.due.saturating_duration_since(Instant::now());
            let handles = [HANDLE(self.me.bell.0 as _), timer.as_ref().copied().unwrap_or_default()];
            unsafe {
                match (pace.wait, &timer) {
                    (Some(_), Ok(t)) => {
                        let ticks = -(left.as_nanos() as i64 / 100).max(1);
                        let _ = SetWaitableTimer(*t, &ticks, 0, None, None, false);
                        MsgWaitForMultipleObjectsEx(Some(&handles), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                    }
                    (Some(_), Err(_)) => {
                        MsgWaitForMultipleObjectsEx(Some(&handles[..1]), left.as_millis() as u32, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                    }
                    (None, _) => {
                        MsgWaitForMultipleObjectsEx(Some(&handles[..1]), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                    }
                }
            }
        }
    }

    fn order(&mut self, o: Order) {
        match o {
            Order::Show(all) => self.show(all),
            Order::Settings(c) => {
                self.cfg = *c;
                self.looked = None;
            }
            Order::Rest(yes) => {
                self.rest = yes;
                self.views.iter_mut().for_each(|v| v.stale = true);
            }
            Order::Again => {
                self.host = None;
                for v in &mut self.views {
                    close(v.window.take());
                    v.stale = true;
                }
            }
            Order::Loaded(path, n, l) => {
                let (Some(gpu), Some(v)) = (&self.gpu, self.views.iter_mut().find(|v| v.show.screen.path == path && v.wanted == n)) else { return };
                v.media = l.and_then(|l| Media::open(gpu, l)).unwrap_or_default();
                v.stale = true;
            }
            Order::Quit => {}
        }
    }

    fn show(&mut self, all: Vec<Show>) {
        // Screens that are gone.
        for i in (0..self.views.len()).rev() {
            if !all.iter().any(|s| s.screen.path == self.views[i].show.screen.path) {
                close(self.views.remove(i).window);
            }
        }
        for s in all {
            let at = match self.views.iter().position(|v| v.show.screen.path == s.screen.path) {
                Some(i) => i,
                None => {
                    self.views.push(View { show: s.clone(), window: None, canvas: Canvas::at(6.0), media: Media::None, wanted: 0, stale: true, over: Over::Nothing });
                    self.views.len() - 1
                }
            };
            let v = &mut self.views[at];
            let news = v.wanted == 0 || v.show.w.source != s.w.source;
            if v.show.screen != s.screen {
                // Another size or another place: the window is made again.
                close(v.window.take());
            }
            v.show = s;
            v.stale = true;
            if news {
                self.next += 1;
                v.wanted = self.next;
                self.load(at);
            }
        }
        self.looked = None;
    }
    fn load(&self, i: usize) {
        let v = &self.views[i];
        let (me, n, path, file) = (self.me.clone(), v.wanted, v.show.screen.path.clone(), v.show.file.clone());
        util::thread("load", move || me.send(Order::Loaded(path, n, media::load(file.as_deref(), u32::MAX))));
    }

    /// Everything needed to draw is there, or as much as can be had right now.
    fn ready(&mut self) -> bool {
        if self.gpu.as_ref().is_some_and(|g| g.lost()) {
            // The driver was updated or has crashed. Everything on the graphics card is gone.
            for v in &mut self.views {
                close(v.window.take());
                (v.canvas, v.media, v.stale) = (Canvas::at(6.0), Media::None, true);
            }
            self.gpu = None;
        }
        if self.gpu.is_none() {
            let Ok(g) = Gpu::new() else { return false };
            self.gpu = Some(g);
            (0..self.views.len()).for_each(|i| self.load(i));
        }
        if self.views.iter().any(|v| v.window.as_ref().is_some_and(|w| !desktop::there(w.0))) {
            // Explorer took them along when it ended.
            self.host = None;
            self.views.iter_mut().for_each(|v| (v.window, v.stale) = (None, true));
        }
        if self.host.is_none() {
            self.host = desktop::host().map(|h| (h, Watch::new(h)));
        }
        let (Some((host, _)), Some(gpu)) = (&self.host, &self.gpu) else { return false };
        let host = *host;
        for v in self.views.iter_mut().filter(|v| v.window.is_none()) {
            let s = &v.show.screen;
            let made = desktop::window(host, s.x, s.y, s.w, s.h).and_then(|h| match chain(gpu, h, s.w as u32, s.h as u32) {
                Ok(c) => Ok((h, c)),
                Err(e) => {
                    let _ = unsafe { DestroyWindow(h) };
                    Err(e)
                }
            });
            if let Err(e) = &made {
                eprintln!("no window behind the icons: {e}");
            }
            v.window = made.ok();
        }
        self.views.iter().all(|v| v.window.is_some())
    }
    fn settle(&self) {
        let Some((host, _)) = &self.host else { return };
        for v in &self.views {
            let s = &v.show.screen;
            if let Some((h, _)) = &v.window {
                if let Err(e) = desktop::settle(*host, *h, s.x, s.y, s.w, s.h) {
                    eprintln!("cannot put it back in its place: {e}");
                }
            }
        }
    }

    /// Draw what has to be drawn, and say how long to wait until the next time; `None`: until something happens.
    fn frame(&mut self) -> Option<Duration> {
        if self.views.is_empty() {
            return None;
        }
        if !self.ready() {
            // Explorer is still starting, or there is no graphics card at the moment.
            return Some(Duration::from_secs(1));
        }
        const LOOK: Duration = Duration::from_millis(500);
        if self.looked.is_none_or(|l| l.elapsed() >= LOOK) {
            self.look();
        }
        let resting = self.rest || self.battery && self.cfg.rest_on_battery;
        let seen = |v: &View, p: Pause| match p {
            Pause::Never => true,
            Pause::Fullscreen => v.over != Over::Full,
            Pause::Covered => v.over == Over::Nothing,
        };
        let any = self.views.iter().any(|v| seen(v, self.cfg.pause));
        self.sound.want(WALL, self.cfg.listen && any && !resting);
        let heard = if self.cfg.listen && any && !resting { self.sound.heard() } else { Default::default() };
        let music = !heard.silent();
        let Some(gpu) = &self.gpu else { return None };
        let now = Instant::now();
        let mut go = false;
        for v in &mut self.views {
            // What has changed is drawn once in any case, so that it is there when the window over it goes away.
            if !seen(v, self.cfg.pause) && !v.stale && !matches!(&v.media, Media::Video(m) if m.waiting()) {
                v.canvas.rest();
                continue;
            }
            let play = !resting && (music || v.show.w.motion.play_in_silence);
            let news = v.media.step(gpu, now, play, v.show.w.motion.rate);
            let moving = !resting && moves(&v.show.w, &heard);
            let waiting = matches!(&v.media, Media::Video(m) if m.waiting());
            go |= moving || waiting;
            if !(moving || news || v.stale) {
                v.canvas.rest();
                continue;
            }
            // The last frame of a song is drawn once more without it, then everything stands still.
            v.stale = moving && seen(v, self.cfg.pause);
            let Some((_, chain)) = &v.window else { continue };
            let size = (v.show.screen.w as u32, v.show.screen.h as u32);
            let mut draw = || -> Result<()> {
                unsafe {
                    let to = gpu.view(&chain.GetBuffer::<ID3D11Texture2D>(0)?)?;
                    gpu.draw(&mut v.canvas, &to, size, &v.show.w, &v.media, &heard, 1.0, now)?;
                    chain.Present(0, DXGI_PRESENT(0)).ok()
                }
            };
            if let Err(e) = draw() {
                eprintln!("cannot draw: {e}");
                v.stale = true;
                return Some(Duration::from_secs(1));
            }
        }
        if go {
            Some(Duration::from_secs_f32(1.0 / self.cfg.fps))
        } else if self.rest {
            None
        } else if !any || resting {
            Some(LOOK)
        } else {
            None
        }
    }
    fn look(&mut self) {
        self.looked = Some(Instant::now());
        self.battery = util::on_battery();
        let places: Vec<RECT> = self.views.iter().map(|v| &v.show.screen).map(|s| RECT { left: s.x, top: s.y, right: s.x + s.w, bottom: s.y + s.h }).collect();
        for (v, o) in self.views.iter_mut().zip(covered(&places)) {
            v.stale |= v.over != o;
            v.over = o;
        }
    }
}

fn close(w: Option<(HWND, IDXGISwapChain1)>) {
    if let Some((h, chain)) = w {
        drop(chain);
        unsafe {
            let _ = DestroyWindow(h);
        }
    }
}
fn chain(gpu: &Gpu, h: HWND, w: u32, height: u32) -> Result<IDXGISwapChain1> {
    unsafe {
        let f: IDXGIFactory2 = gpu.dev.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: w,
            Height: height,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            ..Default::default()
        };
        let c = f.CreateSwapChainForHwnd(&gpu.dev, h, &desc, None, None)?;
        let _ = f.MakeWindowAssociation(h, DXGI_MWA_NO_ALT_ENTER | DXGI_MWA_NO_WINDOW_CHANGES);
        Ok(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_do_not_put_off_the_next_frame() {
        let (t, ms) = (Instant::now(), Duration::from_millis);
        let mut p = Pace { wait: None, due: t };
        assert!(p.draws(false, t));
        p.next(Some(ms(16)), false, t, t + ms(2));
        assert!((3..16).all(|i| !p.draws(false, t + ms(i))));
        assert!(p.draws(false, t + ms(17)));
        // One that came late does not make the next one late.
        p.next(Some(ms(16)), false, t + ms(17), t + ms(18));
        assert_eq!(p.due, t + ms(32));
        // An order is drawn at once, however many come.
        for i in 20..30 {
            assert!(p.draws(true, t + ms(i)));
            p.next(Some(ms(16)), true, t + ms(i), t + ms(i));
        }
        assert_eq!(p.due, t + ms(45));
        // After a long rest it does not catch up.
        p.next(None, false, t + ms(45), t + ms(45));
        assert!(p.draws(false, t + ms(9000)));
        p.next(Some(ms(16)), false, t + ms(9000), t + ms(9001));
        assert_eq!(p.due, t + ms(9016));
    }
}

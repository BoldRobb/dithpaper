//! The loop that ties it together: wait, take what happened, change the state, draw.
use crate::state::*;
use crate::ui::Ui;
use crate::wall::{Show, Wall};
use crate::window::{self, Call, Ev, Win};
use crate::{views, window::push};
use dithpaper_core::config::{Config, Theme};
use dithpaper_core::hear::{flip, Program};
use dithpaper_core::lang::{self, named, tr};
use dithpaper_core::library::Library;
use dithpaper_core::sound::{Pretend, Tuning, RATE};
use dithpaper_core::store::write_atomic;
use dithpaper_core::wallpaper::{kind_of, Ink, Source, PICTURES, VIDEOS};
use dithpaper_engine::media::{self, Media};
use dithpaper_engine::{Canvas, Gpu};
use dithpaper_platform::ear::{Sound, WINDOW};
use dithpaper_platform::{install, screens, tray, util};
use smooth_shapes::color::{Color, Palette};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How long nothing changes before it is written to the disk.
const SETTLE: Duration = Duration::from_millis(500);

/// The answer of something that took its time on another thread.
enum Answer {
    Import(Vec<PathBuf>),
    Change(Vec<PathBuf>),
    Said(String),
    /// What is under the pointer while a colour is taken from the screen, `None` when somebody thinks better of it.
    Picked(Option<Color>),
}

struct App {
    st: State,
    win: Option<Win>,
    wall: Wall,
    sound: Arc<Sound>,
    owner: HWND,
    pretend: Pretend,
    pretended: Instant,
    /// What the wallpaper was before the list was changed, to know what to tell the wall.
    saved: Config,
    changed: Option<Instant>,
    shuffled: Instant,
    pointer: (f32, f32),
    visible: bool,
    answers: (Sender<Answer>, Receiver<Answer>),
    /// The colour before one was taken from the screen, and what the accent was called.
    before: (Color, String),
    quit: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
}
/// Go on by one step, unless one is under way. Window procedures call this from the loops Windows has of its own.
pub fn tick() -> Option<Duration> {
    if BUSY.replace(true) {
        return None;
    }
    let wait = APP.with_borrow_mut(|a| a.as_mut().and_then(|a| a.step()));
    BUSY.set(false);
    wait
}

pub fn config_file() -> PathBuf {
    util::data_dir().join("config.toml")
}
pub fn read_config() -> Config {
    let Ok(text) = std::fs::read_to_string(config_file()) else { return Config::default() };
    Config::read(&text).unwrap_or_else(|_| {
        // Somebody may want to know what stood there.
        let _ = std::fs::rename(config_file(), config_file().with_extension("bad"));
        Config::default()
    })
}

pub fn run(quiet: bool) -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let cfg = read_config();
    lang::choose(cfg.language, &util::language());
    let owner = window::owner()?;
    tray::add(owner, dithpaper_core::APP);
    let (wall, sound) = Wall::start(&cfg)?;
    let mut st = State::new(cfg.clone(), Library::open(&util::data_dir()), screens::all());
    if !cfg.one_for_all {
        st.screen = st.screens.first().map(|s| s.path.clone());
    }
    (st.autostart, st.installed) = (install::autostart(), install::installed());
    let now = Instant::now();
    let mut app = App {
        st,
        win: None,
        wall,
        sound,
        owner,
        pretend: Pretend::default(),
        pretended: now,
        saved: cfg,
        changed: None,
        shuffled: now,
        pointer: (-1.0, -1.0),
        visible: true,
        answers: channel(),
        before: (ACCENT, String::new()),
        quit: false,
    };
    app.tune();
    app.show();
    if !quiet {
        app.open();
    }
    APP.set(Some(app));
    loop {
        let wait = tick();
        if APP.with_borrow(|a| a.as_ref().is_none_or(|a| a.quit)) {
            break;
        }
        unsafe {
            let ms = wait.map_or(u32::MAX, |d| d.as_millis().min(u32::MAX as u128 - 1) as u32);
            MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
    let app = APP.take();
    tray::remove(owner);
    if let Some(mut a) = app {
        a.keep(true);
        a.win = None;
        a.wall.quit();
    }
    // The windows behind the icons belong to that thread, and only it can close them.
    let since = Instant::now();
    while !crate::wall::DONE.load(Ordering::SeqCst) && since.elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

impl App {
    fn step(&mut self) -> Option<Duration> {
        while let Some(e) = window::next() {
            self.event(e);
            if self.quit {
                return None;
            }
        }
        while let Ok(a) = self.answers.1.try_recv() {
            self.answer(a);
        }
        self.keep(false);
        let now = Instant::now();
        if self.st.cfg.shuffle && now >= self.next_shuffle() {
            self.shuffle();
        }
        let mut wait = self.changed.is_some().then_some(Duration::from_millis(100));
        if self.st.edit.as_ref().is_some_and(|e| e.changed.is_some()) {
            wait = Some(Duration::from_millis(100));
        }
        if self.st.cfg.shuffle {
            let left = self.next_shuffle().saturating_duration_since(now);
            wait = Some(wait.map_or(left, |w| w.min(left)));
        }
        match self.draw(now) {
            Some(d) => Some(wait.map_or(d, |w| w.min(d))),
            None => wait,
        }
    }

    // ---- the window ----

    fn open(&mut self) {
        if self.win.is_none() {
            match Win::open(self.dark()) {
                Ok(w) => self.win = Some(w),
                Err(e) => return crate::failed(&e),
            }
            self.paint_anew();
            self.sound.want(WINDOW, true);
        }
        if let Some(w) = &self.win {
            w.show();
        }
        self.st.stale = true;
    }
    fn close(&mut self) {
        self.commit();
        self.keep(true);
        self.sound.want(WINDOW, false);
        self.win = None;
        self.st.popup = None;
        self.st.hover = None;
        self.st.spots.clear();
        self.st.ease.clear();
        self.st.beat = false;
    }
    fn dark(&self) -> bool {
        match self.st.cfg.theme {
            Theme::System => util::dark(),
            t => t == Theme::Dark,
        }
    }
    /// Windows or somebody here has chosen dark or light.
    fn paint_anew(&mut self) {
        self.st.pal = Palette::new(self.dark(), accent(&self.st.cfg.accent), 0.7);
        self.st.calm = !util::animations();
        self.st.stale = true;
        if let Some(w) = &self.win {
            w.theme(self.dark());
        }
    }

    fn draw(&mut self, now: Instant) -> Option<Duration> {
        let win = self.win.as_mut()?;
        if !win.seen() {
            return None;
        }
        let tuning = Tuning { sensitivity: self.st.cfg.sensitivity, smoothing: self.st.cfg.smoothing };
        let heard = if self.st.cfg.listen && !self.st.paused { self.sound.heard() } else { Default::default() };
        let music = !heard.silent();
        let programs = self.sound.programs();
        if programs != self.st.programs {
            self.st.programs = programs;
            self.st.stale = true;
        }
        let ended = !self.st.heard.silent() && !music;
        self.st.heard = heard;
        // Somebody points at a wallpaper or tries one: make up a beat.
        let trying = self.st.beat && self.st.page == Page::Editor || !music && matches!(self.st.hover, Some(Act::Show(_) | Act::Edit(_) | Act::Favour(_)));
        if trying {
            let step = Duration::from_secs_f32(1.0 / RATE);
            if now.saturating_duration_since(self.pretended) > step * 10 {
                self.pretended = now;
            }
            while self.pretended <= now {
                self.pretend.step(tuning);
                self.pretended += step;
            }
        }
        if win.pics.collect(&win.gpu) {
            self.st.stale = true;
        }
        // The hint next to the pointer comes a little later.
        let hint = self.st.hover.is_some() && now.saturating_duration_since(self.st.since) < Duration::from_millis(500);
        let busy = std::mem::take(&mut win.pics.busy);
        if !(self.st.stale || music || ended || trying || busy || hint || self.st.moving(now)) {
            win.pics.trim(now);
            // The list of programs is looked at again while somebody can see it.
            return (self.st.page == Page::Settings).then_some(Duration::from_millis(700));
        }
        self.st.stale = false;
        self.st.settle(now);
        self.st.maximized = unsafe { IsZoomed(win.h).as_bool() };
        let (st, pretend) = (&mut self.st, self.pretend.heard());
        let mut spots = vec![];
        let done = win.paint(|p, gpu, pics| {
            let mut u = Ui::new(p, st, pics, now);
            views::all(&mut u, gpu, pretend);
            spots = u.spots;
        });
        self.st.spots = spots;
        if let Err(e) = done {
            if win.gpu.lost() {
                // The driver was updated or has crashed: make all of it again.
                self.win = None;
                self.open();
                return Some(Duration::ZERO);
            }
            eprintln!("cannot paint: {e}");
            return Some(Duration::from_millis(250));
        }
        let k = win.scale();
        let holes = self.st.spots.iter().map(|s| RECT { left: (s.r.x * k) as i32, top: (s.r.y * k) as i32, right: (s.r.right() * k) as i32, bottom: (s.r.bottom() * k) as i32 }).collect();
        window::HOLES.set(holes);
        // What lies under a pointer that stands still may have changed.
        self.point();
        Some(Duration::ZERO)
    }

    // ---- what happens ----

    fn event(&mut self, e: Ev) {
        let k = self.win.as_ref().map_or(1.0, |w| w.scale());
        match e {
            Ev::Move(x, y) => {
                self.pointer = (x as f32 / k, y as f32 / k);
                self.point();
                if let Some(a) = self.st.pressed.clone() {
                    self.drag(&a);
                }
            }
            Ev::Leave => {
                if self.st.pressed.is_none() {
                    self.pointer = (-1.0, -1.0);
                    self.point();
                }
            }
            Ev::Press(x, y, twice) => {
                self.pointer = (x as f32 / k, y as f32 / k);
                self.point();
                self.st.focus = None;
                let hit = self.st.hit(self.pointer.0, self.pointer.1).map(|s| s.act.clone());
                if !matches!(hit, Some(Act::Field(_))) {
                    self.commit();
                }
                if let Some(a) = hit {
                    if let (Act::Slide(p), true) = (&a, twice) {
                        if let Some(v) = self.st.usual(*p) {
                            self.mark(*p);
                            self.set(*p, Value::Number(v));
                        }
                        return;
                    }
                    if matches!(a, Act::Slide(_) | Act::Shade | Act::Hue) {
                        match &a {
                            Act::Slide(p) => self.mark(*p),
                            _ => self.mark_ink(),
                        }
                        self.drag(&a);
                    }
                    self.st.pressed = Some(a);
                }
                self.st.stale = true;
            }
            Ev::Release => {
                if let Some(a) = self.st.pressed.take() {
                    self.st.stale = true;
                    let over = self.st.hit(self.pointer.0, self.pointer.1).is_some_and(|s| s.act == a);
                    if over && !matches!(a, Act::Slide(_) | Act::Shade | Act::Hue) {
                        self.act(a);
                    }
                }
            }
            Ev::Wheel(n) => {
                if let Some(a) = self.st.area_at(self.pointer.0).filter(|_| self.st.popup.is_none()) {
                    self.st.scroll_by(a, -n * 96.0);
                }
            }
            Ev::Key(k) => self.key(VIRTUAL_KEY(k)),
            Ev::Char(c) => {
                if let Some(f) = self.st.field.as_mut().filter(|_| !c.is_control()) {
                    if f.text.chars().count() < 64 {
                        let at = f.text.char_indices().nth(f.at).map_or(f.text.len(), |(i, _)| i);
                        f.text.insert(at, c);
                        f.at += 1;
                        self.st.stale = true;
                    }
                }
            }
            Ev::Size => {
                self.st.popup = None;
                self.st.stale = true;
            }
            Ev::Read => self.st.stale = true,
            Ev::Close => self.close(),
            Ev::Drop(files) => self.import(files),
            Ev::Tray(menu) => {
                if menu {
                    self.menu()
                } else {
                    self.open()
                }
            }
            Ev::Settings => self.paint_anew(),
            Ev::Screens => {
                self.st.screens = screens::all();
                if self.st.screen.as_ref().is_some_and(|p| !self.st.screens.iter().any(|s| s.path == *p)) {
                    self.st.screen = None;
                }
                self.st.stale = true;
                self.show();
            }
            Ev::Explorer => {
                tray::add(self.owner, dithpaper_core::APP);
                self.wall.again();
            }
            Ev::Visible(v) => {
                self.visible = v;
                self.wall.rest(!v || self.st.paused);
            }
            Ev::Ending => {
                self.commit();
                self.keep(true);
            }
            Ev::Call(Call::Show) => self.open(),
            Ev::Call(Call::Quit) => self.quit = true,
            Ev::Call(Call::Nothing) => {}
        }
    }
    fn point(&mut self) {
        let hit = self.st.hit(self.pointer.0, self.pointer.1).map(|s| s.act.clone());
        window::hand(hit.as_ref().is_some_and(|a| !matches!(a, Act::Nothing | Act::Dismiss | Act::Field(_))));
        if hit != self.st.hover {
            self.st.hover = hit;
            self.st.since = Instant::now();
            self.st.stale = true;
        }
    }
    fn mark(&mut self, p: Place) {
        if p.table == Table::Editor {
            self.st.mark();
        }
    }
    /// Change a setting and tell everybody who goes by it.
    fn set(&mut self, p: Place, v: Value) {
        self.st.write(p, v);
        match p.table {
            Table::Editor => self.edited(),
            Table::Settings => self.configured(),
        }
    }
    fn configured(&mut self) {
        self.changed = Some(Instant::now());
        let (new, old) = (&self.st.cfg, &self.saved);
        let (language, theme, one) = (new.language != old.language, (new.theme, &new.accent) != (old.theme, &old.accent), new.one_for_all != old.one_for_all);
        if language {
            lang::choose(new.language, &util::language());
        }
        if !old.shuffle && new.shuffle {
            self.shuffled = Instant::now();
        }
        if one {
            self.st.screen = if new.one_for_all { None } else { self.st.screens.first().map(|s| s.path.clone()) };
        }
        self.saved = self.st.cfg.clone();
        if theme {
            self.paint_anew();
        }
        self.tune();
        self.show();
    }
    fn tune(&self) {
        self.sound.settings(&self.st.cfg);
        self.wall.settings(&self.st.cfg);
    }
    /// The wallpaper in the editor is another one now.
    fn edited(&mut self) {
        self.st.stale = true;
        if self.st.edit.as_ref().is_some_and(|e| self.on_screen(&e.id)) {
            self.show();
        }
    }
    fn on_screen(&self, id: &str) -> bool {
        self.st.screens.iter().any(|s| self.st.shown_on(s) == id)
    }
    /// Tell the wall what every screen shows. What is in the editor counts the way it looks there.
    fn show(&self) {
        let all = self.st.screens.iter().map(|s| {
            let e = self.st.lib.or_first(self.st.cfg.on(&s.path));
            let w = self.st.edit.as_ref().filter(|x| x.id == e.id).map_or(&e.w, |x| &x.w).clone();
            Show { screen: s.clone(), file: self.st.lib.path(&w), w }
        });
        self.wall.show(all.collect());
    }

    fn drag(&mut self, a: &Act) {
        let Some(s) = self.st.spots.iter().find(|s| s.act == *a) else { return };
        let r = s.whole;
        let (x, y) = self.pointer;
        match a {
            Act::Slide(p) => {
                // The knob is 7 wide on each side, and so is what the spot sticks out.
                let k = ((x - r.x - 14.0) / (r.w - 28.0)).clamp(0.0, 1.0);
                if let Some(View::Slider { min, max, .. }) = self.st.view(*p) {
                    self.set(*p, Value::Number(min + (max - min) * k));
                }
            }
            Act::Shade | Act::Hue => {
                let (kx, ky) = (((x - r.x) / r.w).clamp(0.0, 1.0), ((y - r.y) / r.h).clamp(0.0, 1.0));
                let Some(Popup::Ink { at, hsv, .. }) = &mut self.st.popup else { return };
                if *a == Act::Hue {
                    hsv[0] = kx.min(0.9999);
                } else {
                    (hsv[1], hsv[2]) = (kx, 1.0 - ky);
                }
                let (at, c) = (*at, from_hsv(*hsv));
                self.ink(at, c);
            }
            _ => {}
        }
    }
    fn ink(&mut self, at: Tint, c: Color) {
        match at {
            Tint::Palette(at) => {
                if let Some(e) = &mut self.st.edit {
                    if let Some(i) = e.w.look.palette.get_mut(at) {
                        *i = Ink(c);
                        e.changed = Some(Instant::now());
                    }
                }
                self.edited();
            }
            Tint::Setting(p) => self.set(p, Value::Ink(c)),
            Tint::Accent => {
                self.st.cfg.accent = c.hex();
                self.configured();
            }
        }
    }
    /// The colour of the program is no part of the wallpaper in the editor, and cannot be undone there.
    fn mark_ink(&mut self) {
        if !matches!(self.st.popup, Some(Popup::Ink { at: Tint::Accent, .. })) {
            self.st.mark();
        }
    }
    fn picked(&mut self, c: Option<Color>) {
        let Some(Popup::Ink { at, hsv, .. }) = &mut self.st.popup else { return };
        let shown = c.unwrap_or(self.before.0);
        *hsv = to_hsv(shown, hsv[0]);
        let at = *at;
        self.ink(at, shown);
        if (at, c) == (Tint::Accent, None) {
            // It may have been that of Windows, or none.
            self.st.cfg.accent = self.before.1.clone();
            self.configured();
        }
        self.st.stale = true;
    }
    /// Change the wallpaper in the editor, so that it can be undone.
    fn change(&mut self, f: impl FnOnce(&mut dithpaper_core::wallpaper::Wallpaper)) {
        self.st.change(f);
        self.edited();
    }

    fn act(&mut self, a: Act) {
        match a {
            Act::Nothing | Act::Slide(_) | Act::Shade | Act::Hue => {}
            Act::Go(Page::Editor) => {
                if self.st.edit.is_none() {
                    let id = self.st.screens.first().map_or(self.st.cfg.wallpaper.clone(), |s| self.st.shown_on(s).to_string());
                    self.edit(&id);
                }
                self.go(Page::Editor);
            }
            Act::Go(p) => self.go(p),
            Act::Filter(i) => {
                self.st.filter = i;
                self.st.scroll.remove(&Area::Gallery);
            }
            Act::Screen(s) => {
                if s.is_some() && self.st.cfg.one_for_all {
                    // They may differ from now on; each keeps what it shows.
                    let now = self.st.cfg.wallpaper.clone();
                    self.st.cfg.one_for_all = false;
                    for s in &self.st.screens {
                        self.st.cfg.screens.entry(s.path.clone()).or_insert(now.clone());
                    }
                    self.configured();
                }
                self.st.screen = s;
            }
            Act::Show(id) => self.put(&id),
            Act::Apply => {
                if let Some(id) = self.st.edit.as_ref().map(|e| e.id.clone()) {
                    self.put(&id);
                }
            }
            Act::Edit(id) => {
                self.edit(&id);
                self.go(Page::Editor);
            }
            Act::Favour(id) => {
                self.st.cfg.favour(&id);
                self.configured();
            }
            Act::Delete(id) => self.delete(&id),
            Act::Share(id) => self.share(&id),
            Act::Import => self.ask(tr("Pictures and videos"), true, Answer::Import),
            Act::ChangeFile => self.ask(tr("Pictures and videos"), false, Answer::Change),
            Act::Flip(p) => {
                if let Some(View::Switch(on)) = self.st.view(p) {
                    self.mark(p);
                    self.set(p, Value::On(!on));
                }
            }
            Act::Open(p) => {
                if let Some(s) = self.st.spots.iter().find(|s| s.act == Act::Open(p)) {
                    self.st.popup = Some(Popup::List(p, s.r));
                }
            }
            Act::Choose(p, i) => {
                self.st.popup = None;
                self.mark(p);
                self.set(p, Value::Index(i));
            }
            Act::Ink(at) => {
                let c = match at {
                    Tint::Palette(i) => self.st.edit.as_ref().and_then(|e| e.w.look.palette.get(i)).map_or(Color::WHITE, |c| c.0),
                    Tint::Setting(p) => match self.st.view(p) {
                        Some(View::Ink(c)) => c,
                        _ => return,
                    },
                    Tint::Accent => Color::parse(&self.st.cfg.accent).unwrap_or(accent(&self.st.cfg.accent)),
                };
                if let Some(s) = self.st.spots.iter().find(|s| s.act == Act::Ink(at)) {
                    self.st.popup = Some(Popup::Ink { at, near: s.r, hsv: to_hsv(c, 0.75) });
                }
            }
            Act::Accent(name) => {
                self.st.cfg.accent = name.into();
                self.configured();
            }
            Act::Dropper => {
                let Some(Popup::Ink { hsv, .. }) = &self.st.popup else { return };
                self.before = (from_hsv(*hsv), self.st.cfg.accent.clone());
                self.mark_ink();
                self.st.say(tr("Click on a colour anywhere. Esc goes back."));
                let (owner, send) = (self.owner.0 as isize, self.answers.0.clone());
                crate::dropper::start(move |c| {
                    let _ = send.send(Answer::Picked(c));
                    wake(owner);
                });
            }
            Act::InkAdd => self.change(|w| {
                // Between the two lightest, so that the picture keeps its look.
                let p = &mut w.look.palette;
                let n = p.len();
                let c = p[n - 2].0.mix(p[n - 1].0, 0.5);
                p.insert(n - 1, Ink(c));
            }),
            Act::InkRemove(i) => {
                self.st.popup = None;
                self.change(|w| {
                    if w.look.palette.len() > 2 && i < w.look.palette.len() {
                        w.look.palette.remove(i);
                    }
                });
            }
            Act::Preset(i) => self.change(|w| w.look.palette = dithpaper_core::wallpaper::inks(dithpaper_core::gallery::PALETTES[i])),
            Act::Source(s) => self.change(|w| *w = w.made_from(&s)),
            Act::Program(exe) => {
                let p = self.st.programs.iter().find(|p| p.exe == exe).cloned().unwrap_or(Program { exe, ..Default::default() });
                flip(&mut self.st.cfg, &p);
                self.configured();
            }
            Act::Field(id) => self.type_in(id),
            Act::Undo | Act::Redo => {
                self.st.back(a == Act::Redo);
                self.edited();
            }
            Act::Reset => {
                let id = self.st.edit.as_ref().map(|e| e.id.clone()).unwrap_or_default();
                let ours = dithpaper_core::gallery::all().into_iter().find(|(i, _)| *i == id).map(|(_, w)| w);
                self.change(|w| {
                    let (name, source) = (w.name.clone(), w.source.clone());
                    *w = ours.unwrap_or(dithpaper_core::wallpaper::Wallpaper { source, ..Default::default() });
                    w.name = name;
                });
            }
            Act::Beat => self.st.beat = !self.st.beat,
            Act::Export => self.export(false),
            Act::Still => self.export(true),
            Act::Autostart => {
                let _ = install::set_autostart(!self.st.autostart);
                self.st.autostart = install::autostart();
            }
            Act::Install => {
                // Another process does it, as this one has to leave for the installed copy.
                let me = std::env::current_exe().unwrap_or_default();
                if std::process::Command::new(me).arg("--install").spawn().is_ok() {
                    self.quit = true;
                }
            }
            Act::Folder => {
                let _ = std::fs::create_dir_all(util::data_dir().join("wallpapers"));
                util::open(&util::data_dir().to_string_lossy());
            }
            Act::Reload => {
                self.keep(true);
                self.st.cfg = read_config();
                self.st.lib.reload();
                self.st.edit = None;
                self.configured();
                match self.st.lib.bad.first() {
                    Some((id, why)) => self.st.say(format!("{id}.toml: {}", why.lines().next().unwrap_or_default())),
                    None => self.st.say(tr("Everything has been read again")),
                }
            }
            Act::Link(l) => util::open(l),
            Act::Pause => {
                self.st.paused = !self.st.paused;
                self.wall.rest(self.st.paused || !self.visible);
            }
            Act::Dismiss => self.st.popup = None,
            Act::Minimize | Act::Maximize => {
                if let Some(w) = &self.win {
                    let how = match a {
                        Act::Minimize => SW_MINIMIZE,
                        _ if self.st.maximized => SW_RESTORE,
                        _ => SW_MAXIMIZE,
                    };
                    unsafe {
                        let _ = ShowWindow(w.h, how);
                    }
                }
            }
            Act::Close => push(Ev::Close),
        }
        self.st.stale = true;
    }
    fn go(&mut self, p: Page) {
        self.st.page = p;
        self.st.popup = None;
    }
    fn put(&mut self, id: &str) {
        self.st.cfg.put(self.st.screen.clone().as_deref(), id);
        if self.st.screen.is_none() && !self.st.cfg.one_for_all {
            self.st.cfg.one_for_all = true;
        }
        self.shuffled = Instant::now();
        let screen = self.st.screen.clone();
        self.configured();
        self.st.screen = screen;
        self.paint_anew();
    }
    fn edit(&mut self, id: &str) {
        self.commit();
        self.keep(true);
        let e = self.st.lib.or_first(id);
        let mut w = e.w.clone();
        if !e.own {
            w.name = named(&w.name);
        }
        self.st.edit = Some(Edit { id: e.id.clone(), w, undo: vec![], redo: vec![], changed: None });
        self.st.scroll.remove(&Area::Editor);
        self.st.scroll.remove(&Area::Shelf);
        self.st.reveal = true;
    }
    fn delete(&mut self, id: &str) {
        if let Err(e) = self.st.lib.delete(id) {
            return self.st.say(e.to_string());
        }
        if self.st.edit.as_ref().is_some_and(|e| e.id == id) {
            self.st.edit = None;
        }
        self.st.cfg.forget(id);
        self.configured();
        self.st.say(tr("Deleted"));
    }

    // ---- files ----

    /// Let the user choose files, on a thread of its own so that the window stays alive.
    fn ask(&self, name: &'static str, many: bool, then: fn(Vec<PathBuf>) -> Answer) {
        let (owner, send) = (self.win.as_ref().map_or(0, |w| w.h.0 as isize), self.answers.0.clone());
        util::thread("choose", move || {
            let mut ends: Vec<&str> = PICTURES.iter().chain(VIDEOS).copied().collect();
            ends.push("gif");
            if many {
                ends.push("toml");
            }
            let _ = send.send(then(util::choose_files(owner, name, &ends, many)));
            wake(owner);
        });
    }
    fn answer(&mut self, a: Answer) {
        match a {
            Answer::Import(files) => self.import(files),
            Answer::Change(files) => {
                let Some(f) = files.first() else { return };
                // Copied like any other; the wallpaper made for it is only there to get a name for the file.
                match self.st.lib.bring(f) {
                    Ok(name) => self.change(|w| w.source = Source::File(name)),
                    Err(e) => self.st.say(e.to_string()),
                }
            }
            Answer::Said(t) => self.st.say(t),
            Answer::Picked(c) => self.picked(c),
        }
    }
    fn import(&mut self, files: Vec<PathBuf>) {
        let mut last = None;
        for f in &files {
            let name = f.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let made = if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("toml")) {
                std::fs::read_to_string(f).map_err(|e| e.to_string()).and_then(|t| self.st.lib.adopt(&t, &name))
            } else if kind_of(&f.to_string_lossy()).is_some() {
                self.st.lib.import(f).map_err(|e| e.to_string())
            } else {
                Err(tr("This kind of file cannot be shown").to_string())
            };
            match made {
                Ok(id) => {
                    if on_paper(f) {
                        let mut w = self.st.lib.or_first(&id).w.clone();
                        w.look.invert = true;
                        let _ = self.st.lib.save(&id, &w);
                    }
                    last = Some(id)
                }
                Err(e) => self.st.say(format!("{}: {e}", f.file_name().unwrap_or_default().to_string_lossy())),
            }
        }
        // One alone is opened right away; of many the gallery shows more.
        if let Some(id) = last {
            if files.len() == 1 {
                self.edit(&id);
                self.go(Page::Editor);
            } else {
                self.st.filter = views::MINE;
                self.go(Page::Gallery);
            }
        }
        self.st.stale = true;
    }
    fn share(&mut self, id: &str) {
        self.keep(true);
        let text = self.st.lib.or_first(id).w.write();
        let (owner, send, name) = (self.win.as_ref().map_or(0, |w| w.h.0 as isize), self.answers.0.clone(), format!("{id}.toml"));
        util::thread("choose", move || {
            if let Some(p) = util::choose_place(owner, "Dithpaper", "toml", &name) {
                let said = write_atomic(&p, text.as_bytes()).map_or_else(|e| e.to_string(), |()| tr("Saved").into());
                let _ = send.send(Answer::Said(said));
                wake(owner);
            }
        });
    }
    /// Draw it once at the size of the screen and keep that as a PNG, or make it the wallpaper Windows has itself.
    fn export(&mut self, still: bool) {
        let Some(e) = &self.st.edit else { return };
        let s = self.st.screens.iter().find(|s| self.st.screen.as_ref().is_none_or(|p| *p == s.path));
        let size = s.map_or((1920, 1080), |s| (s.w as u32, s.h as u32));
        let (w, file, name) = (e.w.clone(), self.st.lib.path(&e.w), format!("{}.png", e.id));
        let (owner, send) = (self.win.as_ref().map_or(0, |w| w.h.0 as isize), self.answers.0.clone());
        util::thread("export", move || {
            let to = if still { Some(util::data_dir().join("still.png")) } else { util::choose_place(owner, "PNG", "png", &name) };
            let Some(to) = to else { return };
            let said = match picture(&w, file.as_deref(), size, &to) {
                Ok(()) if still && !util::set_still(&to) => tr("Windows did not take the picture").into(),
                Ok(()) => tr("Saved").to_string(),
                Err(e) => e.message(),
            };
            let _ = send.send(Answer::Said(said));
            wake(owner);
        });
    }
    /// Write down what has changed, once it has been left alone for a moment.
    fn keep(&mut self, now: bool) {
        let old = |t: Instant| now || t.elapsed() >= SETTLE;
        if let Some(e) = self.st.edit.as_mut().filter(|e| e.changed.is_some_and(old)) {
            e.changed = None;
            let (was, w) = (e.id.clone(), e.w.clone());
            match self.st.lib.save(&was, &w) {
                Ok(id) => {
                    if id != was {
                        // One of ours was changed, so there is a copy now. Whoever showed it shows the copy.
                        let shown: Vec<String> = self.st.screens.iter().filter(|s| self.st.shown_on(s) == was).map(|s| s.path.clone()).collect();
                        if self.st.cfg.wallpaper == was {
                            self.st.cfg.wallpaper = id.clone();
                        }
                        for s in shown.iter().filter(|_| !self.st.cfg.one_for_all) {
                            self.st.cfg.screens.insert(s.clone(), id.clone());
                        }
                        self.changed = Some(Instant::now());
                        if let Some(e) = &mut self.st.edit {
                            e.id = id.clone();
                            e.w.name = self.st.lib.or_first(&id).w.name.clone();
                        }
                        self.saved = self.st.cfg.clone();
                        self.show();
                    }
                    self.paint_anew();
                }
                Err(e) => self.st.say(e.to_string()),
            }
        }
        if self.changed.is_some_and(old) {
            self.changed = None;
            if let Err(e) = write_atomic(&config_file(), self.st.cfg.write().as_bytes()) {
                self.st.say(e.to_string());
            }
        }
    }

    // ---- changing by itself ----

    fn next_shuffle(&self) -> Instant {
        self.shuffled + Duration::from_secs_f32(self.st.cfg.shuffle_minutes * 60.0)
    }
    /// The next wallpaper of the list on every screen.
    fn shuffle(&mut self) {
        self.shuffled = Instant::now();
        let liked = &self.st.cfg.favourites;
        let all: Vec<String> = self.st.lib.all.iter().map(|e| e.id.clone()).filter(|id| !self.st.cfg.shuffle_favourites || liked.contains(id)).collect();
        if all.is_empty() {
            return;
        }
        let after = |id: &str| all[all.iter().position(|a| a == id).map_or(0, |i| (i + 1) % all.len())].clone();
        if self.st.cfg.one_for_all {
            let id = after(&self.st.cfg.wallpaper);
            self.st.cfg.put(None, &id);
        } else {
            for s in self.st.screens.clone() {
                let id = after(self.st.cfg.on(&s.path));
                self.st.cfg.put(Some(&s.path), &id);
            }
        }
        self.configured();
        self.paint_anew();
    }
    fn menu(&mut self) {
        let item = |id, text: &str, checked| tray::Item { id, text: text.into(), checked };
        let chosen =
            tray::menu(self.owner, &[item(1, tr("Open Dithpaper"), false), item(2, tr("Next wallpaper"), false), item(3, tr("Pause"), self.st.paused), item(0, "", false), item(4, tr("Quit"), false)]);
        match chosen {
            1 => self.open(),
            2 => self.shuffle(),
            3 => self.act(Act::Pause),
            4 => self.quit = true,
            _ => {}
        }
    }

    // ---- the keyboard ----

    fn type_in(&mut self, id: FieldId) {
        self.commit();
        let text = match id {
            FieldId::Name => self.st.edit.as_ref().map(|e| e.w.name.clone()),
            FieldId::Hex => match &self.st.popup {
                Some(Popup::Ink { hsv, .. }) => Some(from_hsv(*hsv).hex()),
                _ => None,
            },
            FieldId::Setting(p) => match self.st.view(p) {
                Some(View::Text(t)) => Some(t.to_string()),
                _ => None,
            },
        };
        if let Some(text) = text {
            self.st.field = Some(Field { id, at: text.chars().count(), text });
        }
    }
    /// Take what has been typed.
    fn commit(&mut self) {
        let Some(f) = self.st.field.take() else { return };
        self.st.stale = true;
        match f.id {
            FieldId::Name => {
                let name = f.text.trim().to_string();
                if !name.is_empty() && self.st.edit.as_ref().is_some_and(|e| e.w.name != name) {
                    self.change(|w| w.name = name);
                }
            }
            FieldId::Hex => {
                if let (Some(c), Some(Popup::Ink { at, hsv, .. })) = (Color::parse(&f.text), &mut self.st.popup) {
                    *hsv = to_hsv(c, hsv[0]);
                    let at = *at;
                    self.mark_ink();
                    self.ink(at, c);
                }
            }
            FieldId::Setting(p) => {
                if f.text.chars().count() >= 2 {
                    self.mark(p);
                    self.set(p, Value::Text(f.text));
                }
            }
        }
    }
    fn key(&mut self, k: VIRTUAL_KEY) {
        let held = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) < 0 };
        let (ctrl, shift) = (held(VK_CONTROL), held(VK_SHIFT));
        self.st.stale = true;
        if let Some(f) = &mut self.st.field {
            let n = f.text.chars().count();
            let byte = |t: &str, i: usize| t.char_indices().nth(i).map_or(t.len(), |(b, _)| b);
            match k {
                VK_RETURN => self.commit(),
                VK_ESCAPE => self.st.field = None,
                VK_LEFT => f.at = f.at.saturating_sub(1),
                VK_RIGHT => f.at = (f.at + 1).min(n),
                VK_HOME => f.at = 0,
                VK_END => f.at = n,
                VK_BACK if f.at > 0 => {
                    f.at -= 1;
                    f.text.remove(byte(&f.text, f.at));
                }
                VK_DELETE if f.at < n => {
                    f.text.remove(byte(&f.text, f.at));
                }
                VK_V if ctrl => {
                    let t: String = pasted().unwrap_or_default().chars().filter(|c| !c.is_control()).take(64 - n.min(64)).collect();
                    let at = byte(&f.text, f.at);
                    f.at += t.chars().count();
                    f.text.insert_str(at, &t);
                }
                _ => {}
            }
            return;
        }
        match k {
            VK_ESCAPE if self.st.popup.is_some() => self.st.popup = None,
            VK_Z if ctrl && self.st.page == Page::Editor => self.act(if shift { Act::Redo } else { Act::Undo }),
            VK_Y if ctrl && self.st.page == Page::Editor => self.act(Act::Redo),
            VK_O if ctrl => self.act(Act::Import),
            VK_1 | VK_2 | VK_3 | VK_4 if ctrl => self.act(Act::Go([Page::Gallery, Page::Editor, Page::Settings, Page::About][(k.0 - VK_1.0) as usize])),
            VK_TAB => {
                let all: Vec<Act> =
                    self.st.spots.iter().map(|s| s.act.clone()).filter(|a| !matches!(a, Act::Nothing | Act::Dismiss | Act::Minimize | Act::Maximize | Act::Close | Act::Shade | Act::Hue)).collect();
                if !all.is_empty() {
                    let at = self.st.focus.as_ref().and_then(|f| all.iter().position(|a| a == f));
                    let n = all.len();
                    self.st.focus = Some(all[at.map_or(if shift { n - 1 } else { 0 }, |i| (i + if shift { n - 1 } else { 1 }) % n)].clone());
                }
            }
            VK_RETURN | VK_SPACE => {
                if let Some(a) = self.st.focus.clone() {
                    self.act(a);
                }
            }
            VK_LEFT | VK_RIGHT => {
                if let Some(Act::Slide(p)) = self.st.focus {
                    if let Some(View::Slider { step, v, .. }) = self.st.view(p) {
                        let step = step * if shift { 10.0 } else { 1.0 };
                        self.mark(p);
                        self.set(p, Value::Number(if k == VK_LEFT { v - step } else { v + step }));
                    }
                }
            }
            VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT => {
                let d = if matches!(k, VK_UP | VK_DOWN) { 96.0 } else { 500.0 };
                if let Some(a) = self.st.area_at(self.pointer.0) {
                    self.st.scroll_by(a, if matches!(k, VK_UP | VK_PRIOR) { -d } else { d });
                }
            }
            _ => {}
        }
    }
}

fn wake(window: isize) {
    unsafe {
        let _ = PostMessageW(Some(util::hwnd(window)), crate::pics::READ, WPARAM(0), LPARAM(0));
    }
}
/// The text on the clipboard.
fn pasted() -> Option<String> {
    unsafe {
        OpenClipboard(None).ok()?;
        // 13 is CF_UNICODETEXT.
        let read = || {
            let h = GetClipboardData(13).ok()?;
            let p = GlobalLock(HGLOBAL(h.0)) as *const u16;
            if p.is_null() {
                return None;
            }
            let n = GlobalSize(HGLOBAL(h.0)) / 2;
            let t = util::text(std::slice::from_raw_parts(p, n));
            let _ = GlobalUnlock(HGLOBAL(h.0));
            Some(t)
        };
        let t = read();
        let _ = CloseClipboard();
        t
    }
}

/// Ink on white paper would light up the whole room, so such a picture begins with light and dark exchanged.
fn on_paper(file: &Path) -> bool {
    if kind_of(&file.to_string_lossy()) != Some(dithpaper_core::wallpaper::Kind::Picture) {
        return false;
    }
    let Ok(p) = media::picture(&file.to_string_lossy(), 96) else { return false };
    let white = p.bgra.as_chunks::<4>().0.iter().filter(|c| c[..3].iter().all(|v| *v > 225)).count();
    white * 10 > (p.w * p.h) as usize * 6
}

/// Draw a wallpaper once, without a window, and save it as a PNG.
pub fn picture(w: &dithpaper_core::wallpaper::Wallpaper, file: Option<&Path>, size: (u32, u32), to: &Path) -> Result<()> {
    let gpu = Gpu::new()?;
    let (t, v) = gpu.target(size.0, size.1)?;
    let mut m = Media::open(&gpu, media::load(file, u32::MAX)?)?;
    // A video needs a moment until its first frame is there, and many begin with a black one.
    let (since, mut seen) = (Instant::now(), 0);
    while matches!(&m, Media::Video(_)) && seen < 45 && since.elapsed() < Duration::from_secs(5) {
        seen += m.step(&gpu, Instant::now(), true, 1.0) as u32;
        std::thread::sleep(Duration::from_millis(15));
    }
    gpu.draw(&mut Canvas::at(6.0), &v, size, w, &m, &Default::default(), 1.0, Instant::now())?;
    media::save_png(to, &media::Pixels { w: size.0, h: size.1, bgra: gpu.read(&t)? })
}

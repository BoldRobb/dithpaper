//! What the window shows, and everything that can be done in it. Nothing here draws.
use dithpaper_core::config::Config;
use dithpaper_core::controls::{editor, settings, Kind, OnOff, Section, Unit};
use dithpaper_core::hear::Program;
use dithpaper_core::library::Library;
use dithpaper_core::sound::Heard;
use dithpaper_core::wallpaper::{Ink, Source, Wallpaper};
use dithpaper_platform::screens::Screen;
use smooth_motion::{Animated, Spring};
use smooth_shapes::color::{readable, rgb, Color, Palette};
use smooth_shapes::Rect;
use std::collections::HashMap;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Gallery,
    Editor,
    Settings,
    About,
}
/// What can be scrolled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Area {
    Gallery,
    /// The settings next to the preview, and the pictures below it.
    Editor,
    Shelf,
    Settings,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Table {
    Editor,
    Settings,
}
/// One setting in one of the two lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub table: Table,
    pub section: usize,
    /// `SWITCH` for the one that turns the whole section on.
    pub control: usize,
}
pub const SWITCH: usize = usize::MAX;

/// What a colour is picked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    Palette(usize),
    Setting(Place),
    /// The colour of the program.
    Accent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldId {
    Name,
    Hex,
    Setting(Place),
}

/// What a click means.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Only takes the click, so that nothing below gets it.
    Nothing,
    Go(Page),
    Filter(usize),
    /// Which screen the gallery is about; `None`: all of them.
    Screen(Option<String>),
    Show(String),
    Edit(String),
    Favour(String),
    Delete(String),
    Share(String),
    Import,
    Slide(Place),
    Flip(Place),
    /// Open the list of a setting.
    Open(Place),
    Choose(Place, usize),
    /// Open the colour picker.
    Ink(Tint),
    /// Take one of the ready colours for the program.
    Accent(&'static str),
    /// Take a colour from anywhere on the screen.
    Dropper,
    InkAdd,
    InkRemove(usize),
    /// The field and the strip of the colour picker.
    Shade,
    Hue,
    Preset(usize),
    /// Make the wallpaper from this picture instead.
    Source(Source),
    ChangeFile,
    /// Listen to this program, or no longer.
    Program(String),
    Field(FieldId),
    Undo,
    Redo,
    Reset,
    Beat,
    Apply,
    Export,
    Still,
    Autostart,
    Install,
    Folder,
    Reload,
    Link(&'static str),
    Pause,
    Dismiss,
    Minimize,
    Maximize,
    Close,
}

#[derive(Clone, Debug)]
pub struct Spot {
    /// What of it can be seen and clicked.
    pub r: Rect,
    /// All of it, for sliders that measure where they were hit.
    pub whole: Rect,
    pub act: Act,
    pub tip: Option<&'static str>,
}

pub enum Popup {
    /// The list of a setting, below its button.
    List(Place, Rect),
    /// The picker for one colour: hue, saturation and value are kept, because black has none of its own.
    Ink { at: Tint, near: Rect, hsv: [f32; 3] },
}

pub struct Field {
    pub id: FieldId,
    pub text: String,
    /// The caret, in characters.
    pub at: usize,
}

pub struct Edit {
    pub id: String,
    pub w: Wallpaper,
    pub undo: Vec<Wallpaper>,
    pub redo: Vec<Wallpaper>,
    /// When it was changed last, until it is saved.
    pub changed: Option<Instant>,
}

pub enum View<'a> {
    Slider { min: f32, max: f32, step: f32, unit: Unit, v: f32 },
    Pick(&'static [&'static str], usize),
    Switch(bool),
    Text(&'a str),
    Inks,
    Ink(Color),
    Accent,
}
pub enum Value {
    Ink(Color),
    Number(f32),
    Index(usize),
    On(bool),
    Text(String),
}

pub struct State {
    pub cfg: Config,
    pub lib: Library,
    pub screens: Vec<Screen>,
    pub editor: Vec<Section<Wallpaper>>,
    pub settings: Vec<Section<Config>>,
    pub page: Page,
    pub filter: usize,
    pub screen: Option<String>,
    pub edit: Option<Edit>,
    pub popup: Option<Popup>,
    pub field: Option<Field>,
    pub spots: Vec<Spot>,
    pub hover: Option<Act>,
    pub since: Instant,
    pub focus: Option<Act>,
    pub pressed: Option<Act>,
    pub scroll: HashMap<Area, Animated>,
    /// How far each of them can be scrolled, from the last time it was drawn.
    pub depth: HashMap<Area, f32>,
    /// Where the pictures of the editor end and its settings begin.
    pub divide: f32,
    /// The picture in use is to be brought into sight.
    pub reveal: bool,
    /// The programs with sound.
    pub programs: Vec<Program>,
    pub ease: HashMap<String, Animated>,
    pub toast: Option<(String, Instant)>,
    pub heard: Heard,
    /// A made-up beat, to try things without music.
    pub beat: bool,
    pub paused: bool,
    pub autostart: bool,
    pub installed: bool,
    pub pal: Palette,
    pub calm: bool,
    pub maximized: bool,
    pub stale: bool,
}

/// The colour of the program unless somebody chooses another. It never follows the wallpaper.
pub const ACCENT: Color = rgb(0xa071ea);
/// What to choose from: ours, that of Windows, and those Smooth offers.
pub const ACCENTS: &[&str] = &["", "windows", "#7aa2f7", "#2dd4bf", "#4ade80", "#facc15", "#fb923c", "#fb7185", "#f472b6", "#ffffff"];
pub fn accent(name: &str) -> Color {
    match name {
        "windows" => dithpaper_platform::util::accent().map(rgb).map(readable),
        n if ACCENTS.contains(&n) => Color::parse(n),
        n => Color::parse(n).map(readable),
    }
    .unwrap_or(ACCENT)
}

fn view<'a, T>(all: &[Section<T>], t: &'a T, p: Place) -> Option<View<'a>> {
    let s = all.get(p.section)?;
    if p.control == SWITCH {
        return s.switch.map(|(get, _): OnOff<T>| View::Switch(get(t)));
    }
    Some(match &s.controls.get(p.control)?.kind {
        Kind::Slider { min, max, step, unit, get, .. } => View::Slider { min: *min, max: *max, step: *step, unit: *unit, v: get(t) },
        Kind::Pick { options, get, .. } => View::Pick(options, get(t)),
        Kind::Switch { get, .. } => View::Switch(get(t)),
        Kind::Text { get, .. } => View::Text(get(t)),
        Kind::Inks => View::Inks,
        Kind::Ink { get, .. } => View::Ink(get(t).0),
        Kind::Accent => View::Accent,
    })
}
fn write<T>(all: &[Section<T>], t: &mut T, p: Place, v: Value) {
    let Some(s) = all.get(p.section) else { return };
    if p.control == SWITCH {
        if let (Some((_, set)), Value::On(b)) = (s.switch, v) {
            set(t, b);
        }
        return;
    }
    match (s.controls.get(p.control).map(|c| &c.kind), v) {
        (Some(Kind::Slider { min, max, step, set, .. }), Value::Number(v)) => {
            // On a step, and exactly at the ends.
            let v = (min + ((v - min) / step).round() * step).clamp(*min, *max);
            set(t, (v * 1000.0).round() / 1000.0)
        }
        (Some(Kind::Pick { set, .. }), Value::Index(i)) => set(t, i),
        (Some(Kind::Switch { set, .. }), Value::On(b)) => set(t, b),
        (Some(Kind::Text { set, .. }), Value::Text(s)) => set(t, s),
        (Some(Kind::Ink { set, .. }), Value::Ink(c)) => set(t, Ink(c)),
        _ => {}
    }
}

impl State {
    pub fn new(cfg: Config, lib: Library, screens: Vec<Screen>) -> State {
        State {
            cfg,
            lib,
            screens,
            editor: editor(),
            settings: settings(),
            page: Page::Gallery,
            filter: 0,
            screen: None,
            edit: None,
            popup: None,
            field: None,
            spots: vec![],
            hover: None,
            since: Instant::now(),
            focus: None,
            pressed: None,
            scroll: HashMap::new(),
            depth: HashMap::new(),
            divide: 0.0,
            reveal: false,
            programs: vec![],
            ease: HashMap::new(),
            toast: None,
            heard: Heard::default(),
            beat: false,
            paused: false,
            autostart: false,
            installed: false,
            pal: Palette::new(true, ACCENT, 0.7),
            calm: false,
            maximized: false,
            stale: true,
        }
    }
    pub fn view(&self, p: Place) -> Option<View<'_>> {
        match p.table {
            Table::Editor => view(&self.editor, &self.edit.as_ref()?.w, p),
            Table::Settings => view(&self.settings, &self.cfg, p),
        }
    }
    pub fn write(&mut self, p: Place, v: Value) {
        match p.table {
            Table::Editor => {
                if let Some(e) = &mut self.edit {
                    write(&self.editor, &mut e.w, p, v);
                    e.changed = Some(Instant::now());
                }
            }
            Table::Settings => write(&self.settings, &mut self.cfg, p, v),
        }
        self.stale = true;
    }
    /// The value a slider starts with, for a double click.
    pub fn usual(&self, p: Place) -> Option<f32> {
        let w;
        let v = match p.table {
            Table::Editor => {
                // One of ours goes back to the way it came, not to the plainest one.
                let e = self.edit.as_ref()?;
                w = dithpaper_core::gallery::all().into_iter().find(|(id, _)| *id == e.id).map(|(_, w)| w).unwrap_or_default();
                view(&self.editor, &w, p)?
            }
            Table::Settings => {
                let c = Config::default();
                return match view(&self.settings, &c, p)? {
                    View::Slider { v, .. } => Some(v),
                    _ => None,
                };
            }
        };
        match v {
            View::Slider { v, .. } => Some(v),
            _ => None,
        }
    }
    /// Remember how it is before something changes.
    pub fn mark(&mut self) {
        if let Some(e) = &mut self.edit {
            if e.undo.last() != Some(&e.w) {
                e.undo.push(e.w.clone());
                if e.undo.len() > 100 {
                    e.undo.remove(0);
                }
            }
            e.redo.clear();
        }
    }
    pub fn change(&mut self, f: impl FnOnce(&mut Wallpaper)) {
        self.mark();
        if let Some(e) = &mut self.edit {
            f(&mut e.w);
            e.changed = Some(Instant::now());
        }
        self.stale = true;
    }
    pub fn back(&mut self, forward: bool) {
        if let Some(e) = &mut self.edit {
            let (from, to) = if forward { (&mut e.redo, &mut e.undo) } else { (&mut e.undo, &mut e.redo) };
            // The last mark may be the way it is now.
            while let Some(w) = from.pop() {
                if w != e.w {
                    to.push(std::mem::replace(&mut e.w, w));
                    e.changed = Some(Instant::now());
                    break;
                }
            }
        }
        self.stale = true;
    }
    pub fn say(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now()));
        self.stale = true;
    }
    /// The wallpaper of a screen, by its number in the library.
    pub fn shown_on(&self, screen: &Screen) -> &str {
        &self.lib.or_first(self.cfg.on(&screen.path)).id
    }
    /// Whether the gallery marks it as the one that is seen.
    pub fn is_shown(&self, id: &str) -> bool {
        self.screens.iter().filter(|s| self.screen.as_ref().is_none_or(|p| *p == s.path)).any(|s| self.shown_on(s) == id)
    }
    /// A value on its way to `to`, by a name of its own.
    pub fn ease(&mut self, key: &str, to: f32, now: Instant) -> f32 {
        let spring = (!self.calm).then_some(Spring::new(26.0, 1.0));
        match self.ease.get_mut(key) {
            None => {
                self.ease.insert(key.into(), Animated::new(to));
                to
            }
            Some(a) => {
                if a.target() != to {
                    a.go(now, to, spring);
                }
                a.value(now)
            }
        }
    }
    pub fn scrolled(&self, p: Area, now: Instant) -> f32 {
        self.scroll.get(&p).map_or(0.0, |a| a.value(now))
    }
    /// What the wheel turns at this place of the window.
    pub fn area_at(&self, x: f32) -> Option<Area> {
        match self.page {
            Page::Gallery => Some(Area::Gallery),
            Page::Editor => Some(if x < self.divide { Area::Shelf } else { Area::Editor }),
            Page::Settings => Some(Area::Settings),
            Page::About => None,
        }
    }
    pub fn scroll_by(&mut self, p: Area, d: f32) {
        let most = self.depth.get(&p).copied().unwrap_or(0.0);
        let a = self.scroll.entry(p).or_insert_with(|| Animated::new(0.0));
        a.go(Instant::now(), (a.target() + d).clamp(0.0, most), (!self.calm).then_some(Spring::new(24.0, 1.0)));
        self.stale = true;
    }
    /// Whether something is still on its way.
    pub fn moving(&self, now: Instant) -> bool {
        self.ease.values().chain(self.scroll.values()).any(|a| !a.settled(now)) || self.toast.is_some()
    }
    pub fn settle(&mut self, now: Instant) {
        if self.toast.as_ref().is_some_and(|t| now.saturating_duration_since(t.1) > Duration::from_secs(4)) {
            self.toast = None;
            self.stale = true;
        }
        if self.ease.len() > 600 {
            self.ease.retain(|_, a| !a.settled(now));
        }
    }
    pub fn hit(&self, x: f32, y: f32) -> Option<&Spot> {
        self.spots.iter().rev().find(|s| s.r.contains(x, y))
    }
}

/// Red, green and blue from hue (0 to 1), saturation and value.
pub fn from_hsv([h, s, v]: [f32; 3]) -> Color {
    let f = |n: f32| {
        let k = (n + h * 6.0) % 6.0;
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    Color { r: f(5.0), g: f(3.0), b: f(1.0), a: 1.0 }
}
/// Grey keeps the hue it is given.
pub fn to_hsv(c: Color, hue: f32) -> [f32; 3] {
    let (most, least) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b));
    let d = most - least;
    if d < 1e-4 {
        return [hue, 0.0, most];
    }
    let h = if most == c.r {
        (c.g - c.b) / d
    } else if most == c.g {
        (c.b - c.r) / d + 2.0
    } else {
        (c.r - c.g) / d + 4.0
    };
    [(h / 6.0).rem_euclid(1.0), d / most, most]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state() -> State {
        let dir = std::env::temp_dir().join(format!("dithpaper-state-{}", std::process::id()));
        State::new(Config::default(), Library::open(&dir), vec![])
    }
    #[test]
    fn colours_survive_the_picker() {
        for c in [0xff0000, 0x12ab9f, 0x5b23a8, 0xffc46b, 0xffffff, 0x000000, 0x808080, 0x0000ff] {
            assert_eq!(from_hsv(to_hsv(rgb(c), 0.3)).hex(), rgb(c).hex());
        }
        assert_eq!(to_hsv(rgb(0), 0.42)[0], 0.42);
    }
    #[test]
    fn undo_goes_back_and_forth() {
        let mut s = state();
        let w = Wallpaper::default();
        s.edit = Some(Edit { id: "a".into(), w: w.clone(), undo: vec![], redo: vec![], changed: None });
        s.change(|w| w.look.cell = 5.0);
        s.change(|w| w.look.cell = 6.0);
        s.back(false);
        assert_eq!(s.edit.as_ref().unwrap().w.look.cell, 5.0);
        s.back(false);
        s.back(false);
        assert_eq!(s.edit.as_ref().unwrap().w, w);
        s.back(true);
        s.back(true);
        assert_eq!(s.edit.as_ref().unwrap().w.look.cell, 6.0);
    }
    #[test]
    fn a_slider_keeps_to_its_steps() {
        let mut s = state();
        s.edit = Some(Edit { id: "a".into(), w: Wallpaper::default(), undo: vec![], redo: vec![], changed: None });
        let p = Place { table: Table::Editor, section: 0, control: 0 };
        for (v, want) in [(4.4, 4.0), (-9.0, 1.0), (900.0, 32.0)] {
            s.write(p, Value::Number(v));
            assert!(matches!(s.view(p), Some(View::Slider { v, .. }) if v == want));
        }
        assert_eq!(s.usual(p), Some(4.0));
    }
}

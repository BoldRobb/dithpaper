//! The controls. A view is a function that draws itself and says in the same pass what can be clicked, as in Smooth.
use crate::pics::Pics;
use crate::state::*;
use dithpaper_core::lang::tr;
use dithpaper_paint::{Align, Painter, TextStyle};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::{rect, Rect};
use std::time::Instant;

pub mod g {
    //! Glyphs of Segoe Fluent Icons.
    pub const GALLERY: char = '\u{E8B9}';
    pub const EDITOR: char = '\u{E9E9}';
    pub const SETTINGS: char = '\u{E713}';
    pub const ABOUT: char = '\u{E946}';
    pub const ADD: char = '\u{E710}';
    pub const EDIT: char = '\u{E70F}';
    pub const HEART: char = '\u{EB51}';
    pub const HEART_FULL: char = '\u{EB52}';
    pub const DELETE: char = '\u{E74D}';
    pub const SHARE: char = '\u{E72D}';
    pub const CHECK: char = '\u{E73E}';
    pub const DOWN: char = '\u{E70D}';
    pub const UNDO: char = '\u{E7A7}';
    pub const REDO: char = '\u{E7A6}';
    pub const RESET: char = '\u{E72C}';
    pub const NOTE: char = '\u{E8D6}';
    pub const PLAY: char = '\u{F5B0}';
    pub const PAUSE: char = '\u{F8AE}';
    pub const SCREEN: char = '\u{E7F4}';
    pub const PICTURE: char = '\u{E91B}';
    pub const EXPORT: char = '\u{E74E}';
    pub const MINIMIZE: char = '\u{E921}';
    pub const MAXIMIZE: char = '\u{E922}';
    pub const RESTORE: char = '\u{E923}';
    pub const CLOSE: char = '\u{E8BB}';
    pub const DROPPER: char = '\u{EF3C}';
}

#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    Primary,
    Normal,
}

pub struct Ui<'a, 'p> {
    pub p: &'a mut Painter<'p>,
    pub st: &'a mut State,
    pub pics: &'a mut Pics,
    pub c: Palette,
    pub now: Instant,
    pub spots: Vec<Spot>,
    clip: Option<Rect>,
}

fn overlap(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    rect(x, y, (a.right().min(b.right()) - x).max(0.0), (a.bottom().min(b.bottom()) - y).max(0.0))
}

impl<'a, 'p> Ui<'a, 'p> {
    pub fn new(p: &'a mut Painter<'p>, st: &'a mut State, pics: &'a mut Pics, now: Instant) -> Self {
        let c = st.pal;
        Ui { p, st, pics, c, now, spots: vec![], clip: None }
    }
    pub fn style(size: f32, weight: u16, color: Color) -> TextStyle {
        TextStyle { size, weight, align: Align::Left, color, wrap: false }
    }
    pub fn text(&self, s: &str, r: Rect, size: f32, weight: u16, col: Color) {
        self.p.text(s, r, Self::style(size, weight, col));
    }
    pub fn text_to(&self, s: &str, r: Rect, size: f32, weight: u16, col: Color, align: Align) {
        self.p.text(s, r, TextStyle { align, ..Self::style(size, weight, col) });
    }
    /// A paragraph; returns how high it is.
    pub fn para(&self, s: &str, r: Rect, size: f32, col: Color) -> f32 {
        let h = self.p.height(s, size, 400, r.w);
        self.p.text(s, rect(r.x, r.y, r.w, h + 2.0), TextStyle { wrap: true, ..Self::style(size, 400, col) });
        h
    }
    pub fn spot(&mut self, r: Rect, act: Act) {
        self.spot_tip(r, act, None);
    }
    pub fn spot_tip(&mut self, r: Rect, act: Act, tip: Option<&'static str>) {
        let seen = self.clip.map_or(r, |c| overlap(r, c));
        if seen.w > 0.0 && seen.h > 0.0 {
            self.spots.push(Spot { r: seen, whole: r, act, tip });
        }
    }
    pub fn hovered(&self, act: &Act) -> bool {
        self.st.hover.as_ref() == Some(act)
    }
    /// From 0 to 1 while the pointer is over it.
    pub fn glow(&mut self, act: &Act) -> f32 {
        let to = if self.hovered(act) { 1.0 } else { 0.0 };
        self.st.ease(&format!("{act:?}"), to, self.now)
    }
    fn focus(&self, r: Rect, radius: f32, act: &Act) {
        if self.st.focus.as_ref() == Some(act) {
            self.p.stroke(r.inset(-3.0, -3.0), radius + 3.0, 2.0, self.c.accent);
        }
    }
    pub fn pics_logo(&self, r: Rect) {
        if let Some(b) = &self.pics.logo {
            self.p.image(b, r, 0.0, 1.0);
        }
    }
    pub fn card(&self, r: Rect, radius: f32) {
        self.p.fill(r, radius, self.c.card);
        self.p.stroke(r, radius, 1.0, self.c.line);
    }
    pub fn icon_button(&mut self, r: Rect, glyph: char, act: Act, tip: &'static str) {
        let k = self.glow(&act);
        self.p.fill(r, r.h / 2.0, self.c.track.alpha(self.c.track.a * k * 1.4));
        self.p.icon(glyph, r, r.h * 0.46, self.c.text.alpha(0.75 + 0.25 * k));
        self.focus(r, r.h / 2.0, &act);
        self.spot_tip(r, act, Some(tip));
    }
    /// How wide a button is with this text.
    pub fn button_width(&self, text: &str, glyph: bool) -> f32 {
        (self.p.measure(text, 13.0, 600) + if glyph { 50.0 } else { 30.0 }).ceil()
    }
    pub fn button(&mut self, r: Rect, glyph: Option<char>, text: &str, look: Look, act: Act) {
        let k = self.glow(&act);
        let (fill, ink) = match look {
            Look::Primary => (self.c.accent.mix(self.c.text.alpha(1.0), 0.12 * k), self.c.on_accent),
            Look::Normal => (self.c.track.alpha(self.c.track.a * (0.85 + 0.6 * k)), self.c.text),
        };
        self.p.fill(r, r.h / 2.0, fill);
        let w = self.p.measure(text, 13.0, 600) + 1.0;
        let all = w + if glyph.is_some() { 21.0 } else { 0.0 };
        let mut x = r.cx() - all / 2.0;
        if let Some(g) = glyph {
            self.p.icon(g, rect(x - 1.0, r.y, 16.0, r.h), 14.0, ink);
            x += 21.0;
        }
        self.text(text, rect(x, r.y, w, r.h), 13.0, 600, ink);
        self.focus(r, r.h / 2.0, &act);
        self.spot(r, act);
    }
    /// A row of choices of which one is taken. Returns how wide it is.
    pub fn segments(&mut self, x: f32, y: f32, key: &str, all: &[(String, Act)], on: usize) -> f32 {
        const H: f32 = 32.0;
        let widths: Vec<f32> = all.iter().map(|a| (self.p.measure(&a.0, 13.0, 600) + 26.0).ceil()).collect();
        let sum: f32 = widths.iter().sum::<f32>() + 6.0;
        self.p.fill(rect(x, y, sum, H), H / 2.0, self.c.well);
        let left: f32 = widths[..on.min(widths.len())].iter().sum();
        let (to, wide) = (self.st.ease(&format!("{key}.x"), left, self.now), self.st.ease(&format!("{key}.w"), widths.get(on).copied().unwrap_or(0.0), self.now));
        self.p.fill(rect(x + 3.0 + to, y + 3.0, wide, H - 6.0), H / 2.0 - 3.0, self.c.raised);
        let mut at = x + 3.0;
        for (i, ((t, act), w)) in all.iter().zip(&widths).enumerate() {
            let k = self.glow(act);
            let col = if i == on { self.c.text } else { self.c.dim.mix(self.c.text, k) };
            let r = rect(at, y, *w, H);
            self.text_to(t, r, 13.0, 600, col, Align::Center);
            self.focus(r.inset(0.0, 3.0), H / 2.0, act);
            self.spot(r, act.clone());
            at += w;
        }
        sum
    }
    pub fn switch(&mut self, right: f32, cy: f32, on: bool, act: Act) {
        let r = rect(right - 38.0, cy - 11.0, 38.0, 22.0);
        let k = self.st.ease(&format!("switch {act:?}"), if on { 1.0 } else { 0.0 }, self.now);
        let track = self.c.track.alpha(self.c.track.a * 1.6);
        self.p.fill(r, 11.0, track.mix(self.c.accent, k).alpha(track.a + (1.0 - track.a) * k));
        self.p.circle(r.x + 11.0 + 16.0 * k, r.cy(), 7.5, self.c.text.alpha(0.9).mix(self.c.on_accent, k));
        self.focus(r, 11.0, &act);
    }
    fn slider(&mut self, r: Rect, k: f32, act: Act) {
        let hot = self.glow(&act).max(if self.st.pressed.as_ref() == Some(&act) { 1.0 } else { 0.0 });
        let bar = rect(r.x, r.cy() - 2.5, r.w, 5.0);
        self.p.fill(bar, 2.5, self.c.track.alpha(self.c.track.a * 1.5));
        self.p.fill(rect(bar.x, bar.y, (bar.w * k).max(5.0), bar.h), 2.5, self.c.accent);
        let x = bar.x + 7.0 + (bar.w - 14.0) * k;
        self.p.circle(x, bar.cy(), 7.0 + hot, self.c.solid.mix(self.c.accent, 0.25));
        self.p.circle(x, bar.cy(), 5.0 + hot, self.c.accent.mix(Color::WHITE, 0.35));
        self.focus(r.inset(-4.0, 3.0), 8.0, &act);
        self.spot(r.inset(-7.0, 0.0), act);
    }
    /// A line to type in. `now` is what stands there while nobody does.
    pub fn field(&mut self, r: Rect, id: FieldId, now: &str, size: f32, weight: u16) {
        let act = Act::Field(id);
        let k = self.glow(&act);
        self.p.fill(r, 9.0, self.c.well.alpha(self.c.well.a * (1.0 + 0.5 * k)));
        let inner = r.inset(10.0, 0.0);
        self.p.clip(inner);
        match &self.st.field {
            Some(f) if f.id == id => {
                self.p.stroke(r, 9.0, 1.5, self.c.accent);
                let x = self.p.shared().caret_at(&f.text, size, weight, f.at, false);
                // The caret stays in sight.
                let off = (x - inner.w + 4.0).max(0.0);
                self.p.typed(&f.text, inner.offset(-off, 0.0), size, weight, self.c.text, false);
                self.p.fill(rect(inner.x + x - off, r.cy() - size * 0.62, 1.5, size * 1.24), 0.0, self.c.accent);
            }
            _ => self.text(now, inner, size, weight, self.c.text),
        }
        self.p.unclip();
        self.spot(r, act);
    }

    /// Scroll `body`, drawing what is in it at the right height; `draw` returns how high it is.
    pub fn scrolled(&mut self, page: Area, body: Rect, draw: impl FnOnce(&mut Self, Rect) -> f32) {
        let most = self.st.depth.get(&page).copied().unwrap_or(0.0);
        let off = self.st.scrolled(page, self.now).clamp(0.0, most.max(0.0));
        self.p.clip(body);
        let before = self.clip.replace(body);
        // Whole pixels, or the dots of the previews would swim.
        let y = ((body.y - off) * self.p.scale).round() / self.p.scale;
        let h = draw(self, rect(body.x, y, body.w, body.h));
        self.clip = before;
        self.p.unclip();
        let deep = (h - body.h).max(0.0);
        self.st.depth.insert(page, deep);
        if deep > 0.0 {
            let long = (body.h * body.h / h).max(36.0);
            let at = body.y + (body.h - long) * (off / deep).min(1.0);
            self.p.fill(rect(body.right() - 5.0, at, 3.0, long), 1.5, self.c.track.alpha(self.c.track.a * 1.8));
        }
    }

    /// One section of settings as a card. Returns how much room it takes, which is none when nothing in it matters now.
    pub fn section(&mut self, table: Table, i: usize, x: f32, y: f32, w: f32) -> f32 {
        const PAD: f32 = 16.0;
        let (title, switched) = match table {
            Table::Editor => (self.st.editor[i].title, self.st.editor[i].switch.is_some()),
            Table::Settings => (self.st.settings[i].title, self.st.settings[i].switch.is_some()),
        };
        let place = |control| Place { table, section: i, control };
        let on = !switched || matches!(self.st.view(place(SWITCH)), Some(View::Switch(true)));
        let shown: Vec<(usize, &'static str)> = match table {
            Table::Editor => {
                let Some(e) = &self.st.edit else { return 0.0 };
                self.st.editor[i].controls.iter().enumerate().filter(|(_, c)| on && (c.when)(&e.w)).map(|(n, c)| (n, c.label)).collect()
            }
            Table::Settings => self.st.settings[i].controls.iter().enumerate().filter(|(_, c)| on && (c.when)(&self.st.cfg)).map(|(n, c)| (n, c.label)).collect(),
        };
        if shown.is_empty() && !switched {
            return 0.0;
        }
        const AFTER: f32 = 12.0;
        let heights: Vec<f32> = shown.iter().map(|(n, _)| self.row_height(place(*n), w - 2.0 * PAD)).collect();
        let h = 48.0 + heights.iter().sum::<f32>() + if shown.is_empty() { 0.0 } else { 8.0 };
        let r = rect(x, y, w, h);
        if !self.p.sees(r) {
            return h + AFTER;
        }
        self.card(r, 14.0);
        self.text(tr_static(title), rect(x + PAD, y, w - 80.0, 48.0), 14.5, 700, self.c.text);
        if switched {
            let act = Act::Flip(place(SWITCH));
            self.switch(r.right() - PAD, y + 24.0, on, act.clone());
            self.spot(rect(x, y, w, 48.0), act);
        }
        let mut at = y + 44.0;
        for ((n, label), h) in shown.into_iter().zip(heights) {
            self.row(place(n), tr_static(label), rect(x + PAD, at, w - 2.0 * PAD, h));
            at += h;
        }
        h + AFTER
    }
    fn row_height(&self, p: Place, w: f32) -> f32 {
        match self.st.view(p) {
            Some(View::Slider { .. }) => 46.0,
            Some(View::Text(_) | View::Accent) => 64.0,
            Some(View::Inks) => {
                let each = 34.0 + 8.0;
                let rows = (dithpaper_core::gallery::PALETTES.len() as f32 / (w / each).floor().max(1.0)).ceil();
                76.0 + rows * 30.0
            }
            _ => 40.0,
        }
    }
    fn row(&mut self, p: Place, label: &str, r: Rect) {
        let Some(v) = self.st.view(p) else { return };
        let (text, dim) = (self.c.text, self.c.dim);
        match v {
            View::Slider { min, max, unit, v, .. } => {
                let shown = unit.show(v);
                let wide = self.p.measure(&shown, 12.5, 600) + 2.0;
                self.text(label, rect(r.x, r.y, r.w - wide - 8.0, 24.0), 13.0, 400, dim);
                self.text_to(&shown, rect(r.right() - wide, r.y, wide, 24.0), 12.5, 600, text, Align::Right);
                self.slider(rect(r.x, r.y + 22.0, r.w, 20.0), (v - min) / (max - min), Act::Slide(p));
            }
            View::Switch(on) => {
                self.text(label, rect(r.x, r.y, r.w - 48.0, r.h), 13.0, 400, dim);
                self.switch(r.right(), r.cy(), on, Act::Flip(p));
                self.spot(r, Act::Flip(p));
            }
            View::Pick(options, i) => {
                let now = tr_static(options[i.min(options.len() - 1)]);
                let name = self.p.measure(label, 13.0, 400) + 1.0;
                let w = (self.p.measure(now, 13.0, 600) + 40.0).min(r.w - name - 10.0).max(96.0);
                self.text(label, rect(r.x, r.y, r.w - w - 8.0, r.h), 13.0, 400, dim);
                let b = rect(r.right() - w, r.cy() - 15.0, w, 30.0);
                let act = Act::Open(p);
                let k = self.glow(&act);
                self.p.fill(b, 9.0, self.c.track.alpha(self.c.track.a * (0.8 + 0.6 * k)));
                self.text(now, rect(b.x + 12.0, b.y, b.w - 36.0, b.h), 13.0, 600, text);
                self.p.icon(g::DOWN, rect(b.right() - 25.0, b.y, 16.0, b.h), 10.0, dim);
                self.focus(b, 9.0, &act);
                self.spot(b, act);
            }
            View::Text(t) => {
                let t = t.to_string();
                self.text(label, rect(r.x, r.y, r.w, 24.0), 13.0, 400, dim);
                self.field(rect(r.x, r.y + 25.0, r.w, 32.0), FieldId::Setting(p), &t, 14.0, 400);
            }
            View::Inks => self.inks(label, r),
            View::Ink(c) => {
                self.text(label, rect(r.x, r.y, r.w - 60.0, r.h), 13.0, 400, dim);
                self.ink(rect(r.right() - 44.0, r.cy() - 14.0, 44.0, 28.0), c, Tint::Setting(p));
            }
            View::Accent => self.accents(label, r),
        }
    }
    /// A colour that opens the picker.
    fn ink(&mut self, s: Rect, c: Color, at: Tint) {
        let act = Act::Ink(at);
        let k = self.glow(&act);
        self.p.fill(s, 9.0, c);
        let open = matches!(self.st.popup, Some(Popup::Ink { at: a, .. }) if a == at);
        self.p.stroke(s, 9.0, if open { 2.0 } else { 1.0 }, if open { self.c.accent } else { self.c.text.alpha(0.18 + 0.4 * k) });
        self.focus(s, 9.0, &act);
        self.spot_tip(s, act, Some(tr("Change this colour")));
    }
    /// The colours of the program in a row, as in Smooth, and at the end one of your own.
    fn accents(&mut self, label: &str, r: Rect) {
        const EACH: f32 = 34.0;
        self.text(label, rect(r.x, r.y, r.w, 24.0), 13.0, 400, self.c.dim);
        let now = self.st.cfg.accent.clone();
        let y = r.y + 42.0;
        let circle = |u: &mut Self, i: usize, act: Act, on: bool, tip: &'static str| {
            let s = rect(r.x + i as f32 * EACH, y - 15.0, 30.0, 30.0);
            let k = u.glow(&act);
            if on || k > 0.0 {
                u.p.stroke(s.inset(1.0, 1.0), 14.0, 2.0, u.c.text.alpha(if on { 0.95 } else { 0.35 * k }));
            }
            u.focus(s.inset(1.0, 1.0), 14.0, &act);
            u.spot_tip(s, act, Some(tip));
            s.cx()
        };
        for (i, name) in ACCENTS.iter().enumerate() {
            let tip = match *name {
                "" => tr("Violet"),
                "windows" => tr("As in Windows"),
                n => n,
            };
            let x = circle(self, i, Act::Accent(name), now == *name, tip);
            self.p.circle(x, y, 10.5, accent(name));
            if *name == "#ffffff" {
                self.p.stroke(rect(x - 10.5, y - 10.5, 21.0, 21.0), 10.5, 1.0, self.c.faint);
            }
            if *name == "windows" {
                self.text_to("W", rect(x - 10.5, y - 10.5, 21.0, 21.0), 11.0, 600, smooth_shapes::color::rgb(0x101014), Align::Center);
            }
        }
        let own = !ACCENTS.contains(&now.as_str());
        let x = circle(self, ACCENTS.len(), Act::Ink(Tint::Accent), own, tr("Another colour"));
        let stops: Vec<(f32, Color)> = (0..=6).map(|i| (i as f32 / 6.0, from_hsv([i as f32 / 6.0, 0.75, 1.0]))).collect();
        self.p.fill_gradient(rect(x - 10.5, y - 10.5, 21.0, 21.0), 10.5, &stops, true);
        if own {
            self.p.circle(x, y, 6.5, accent(&now));
        } else {
            self.p.icon(g::ADD, rect(x - 10.5, y - 10.5, 21.0, 21.0), 11.0, smooth_shapes::color::rgb(0x101014));
        }
    }
    fn inks(&mut self, label: &str, r: Rect) {
        let Some(e) = &self.st.edit else { return };
        let all: Vec<Color> = e.w.look.palette.iter().map(|i| i.0).collect();
        self.text(label, rect(r.x, r.y, r.w, 24.0), 13.0, 400, self.c.dim);
        let more = all.len() < dithpaper_core::wallpaper::MOST_INKS;
        let n = all.len() + more as usize;
        let w = ((r.w + 6.0) / n as f32 - 6.0).min(44.0);
        for (i, c) in all.iter().enumerate() {
            self.ink(rect(r.x + i as f32 * (w + 6.0), r.y + 27.0, w, 32.0), *c, Tint::Palette(i));
        }
        if more {
            let s = rect(r.x + all.len() as f32 * (w + 6.0), r.y + 27.0, w, 32.0);
            let k = self.glow(&Act::InkAdd);
            self.p.fill(s, 9.0, self.c.track.alpha(self.c.track.a * (0.6 + 0.8 * k)));
            self.p.icon(g::ADD, s, 12.0, self.c.dim);
            self.spot_tip(s, Act::InkAdd, Some(tr("Add a colour")));
        }
        let (mut x, mut y) = (r.x, r.y + 71.0);
        for (i, p) in dithpaper_core::gallery::PALETTES.iter().enumerate() {
            if x + 34.0 > r.right() + 0.5 {
                (x, y) = (r.x, y + 30.0);
            }
            let s = rect(x, y, 34.0, 20.0);
            let act = Act::Preset(i);
            let k = self.glow(&act);
            // Hard steps, as they are on the screen.
            let mut stops = vec![];
            for (n, c) in p.iter().enumerate() {
                let c = smooth_shapes::color::rgb(*c);
                stops.extend([(n as f32 / p.len() as f32, c), ((n + 1) as f32 / p.len() as f32, c)]);
            }
            self.p.fill_gradient(s, 6.0, &stops, true);
            self.p.stroke(s, 6.0, 1.0, self.c.text.alpha(0.15 + 0.6 * k));
            self.spot_tip(s, act, Some(tr("Take these colours")));
            x += 42.0;
        }
    }
}

/// The labels of the lists are `&'static str`, so they can be looked up as they are.
pub fn tr_static(t: &'static str) -> &'static str {
    dithpaper_core::lang::tr(t)
}

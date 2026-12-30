//! The pages of the window.
use crate::state::*;
use crate::ui::{g, tr_static, Look, Ui};
use dithpaper_core::gallery::SCENES;
use dithpaper_core::lang::{named, tr};
use dithpaper_core::sound::Heard;
use dithpaper_core::wallpaper::{Source, Wallpaper};
use dithpaper_engine::Gpu;
use dithpaper_paint::Align;
use dithpaper_platform::util;
use smooth_motion::Animated;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};

/// How high the strip is that moves the window.
pub const CAPTION: f32 = 44.0;
const SIDE: f32 = 212.0;
const PAD: f32 = 24.0;

pub fn all(u: &mut Ui, gpu: &Gpu, pretend: &Heard) {
    let a = u.p.area();
    let mut body = a;
    let side = body.cut_left(SIDE);
    let (top, low) = if util::transparency() { u.c.tint } else { (u.c.solid, u.c.solid) };
    u.p.fill_gradient(a, 0.0, &[(0.0, top), (1.0, low)], false);
    // The page lies on a sheet of its own, the list of pages on the bare glass.
    u.p.fill(rect(SIDE, 0.0, a.w - SIDE + 20.0, a.h), 0.0, if u.c.dark { Color::BLACK.alpha(0.22) } else { Color::WHITE.alpha(0.35) });
    u.p.fill(rect(SIDE, 0.0, 1.0, a.h), 0.0, u.c.line);
    sidebar(u, side);
    body.cut_top(CAPTION);
    match u.st.page {
        Page::Gallery => gallery(u, gpu, pretend, body),
        Page::Editor => editor(u, gpu, pretend, body),
        Page::Settings => settings(u, body),
        Page::About => about(u, body),
    }
    caption(u, a);
    popup(u, a);
    toast(u, a);
    tip(u, a);
}

fn caption(u: &mut Ui, a: Rect) {
    let big = if u.st.maximized { g::RESTORE } else { g::MAXIMIZE };
    for (i, (glyph, act)) in [(g::CLOSE, Act::Close), (big, Act::Maximize), (g::MINIMIZE, Act::Minimize)].into_iter().enumerate() {
        let r = rect(a.right() - 46.0 * (i + 1) as f32, 0.0, 46.0, 34.0);
        let k = u.glow(&act);
        let red = act == Act::Close;
        u.p.fill(r, 0.0, if red { smooth_shapes::color::rgb(0xc42b1c).alpha(k) } else { u.c.track.alpha(u.c.track.a * k) });
        u.p.icon(glyph, r, 10.0, if red { u.c.text.mix(Color::WHITE, k) } else { u.c.text });
        u.spot(r, act);
    }
}

fn sidebar(u: &mut Ui, r: Rect) {
    u.pics_logo(rect(20.0, 20.0, 28.0, 28.0));
    u.text("Dithpaper", rect(58.0, 20.0, 140.0, 28.0), 17.0, 700, u.c.text);
    let pages = [(Page::Gallery, g::GALLERY, tr("Gallery")), (Page::Editor, g::EDITOR, tr("Editor")), (Page::Settings, g::SETTINGS, tr("Settings")), (Page::About, g::ABOUT, tr("About"))];
    let on = pages.iter().position(|p| p.0 == u.st.page).unwrap_or(0);
    let y = u.st.ease("side", on as f32, u.now) * 42.0 + 72.0;
    u.p.fill(rect(12.0, y, r.w - 24.0, 38.0), 11.0, u.c.raised);
    u.p.fill(rect(12.0, y + 11.0, 3.0, 16.0), 1.5, u.c.accent);
    for (i, (page, glyph, name)) in pages.into_iter().enumerate() {
        let b = rect(12.0, 72.0 + i as f32 * 42.0, r.w - 24.0, 38.0);
        let act = Act::Go(page);
        let k = if i == on { 0.0 } else { u.glow(&act) };
        u.p.fill(b, 11.0, u.c.glow.alpha(u.c.glow.a * k));
        let col = if i == on { u.c.text } else { u.c.dim };
        u.p.icon(glyph, rect(b.x + 12.0, b.y, 18.0, b.h), 16.0, col);
        u.text(name, rect(b.x + 42.0, b.y, b.w - 50.0, b.h), 14.0, if i == on { 600 } else { 400 }, col);
        u.spot(b, act);
    }
    // What is heard, and the switch that stops all of it.
    let c = rect(12.0, r.bottom() - 100.0, r.w - 24.0, 88.0);
    u.card(c, 14.0);
    let k = u.glow(&Act::Go(Page::Settings));
    u.p.fill(c, 14.0, u.c.glow.alpha(u.c.glow.a * k * 0.6));
    u.spot(c, Act::Go(Page::Settings));
    let silent = u.st.heard.silent();
    let playing = u.st.programs.iter().find(|p| p.playing && dithpaper_core::hear::counts(&u.st.cfg, p)).map(|p| p.name.clone());
    let said = if u.st.paused {
        tr("Paused")
    } else if !u.st.cfg.listen {
        tr("Not listening")
    } else if silent {
        tr("Silence")
    } else {
        playing.as_deref().unwrap_or(tr("Listening"))
    };
    u.text(said, rect(c.x + 14.0, c.y + 8.0, c.w - 60.0, 26.0), 13.0, 600, u.c.text);
    let (glyph, name) = if u.st.paused { (g::PLAY, tr("Go on")) } else { (g::PAUSE, tr("Pause")) };
    u.icon_button(rect(c.right() - 40.0, c.y + 6.0, 30.0, 30.0), glyph, Act::Pause, name);
    const N: usize = 22;
    let area = rect(c.x + 14.0, c.y + 42.0, c.w - 28.0, 34.0);
    let step = area.w / N as f32;
    for i in 0..N {
        let v = u.st.heard.bars[i * u.st.heard.bars.len() / N];
        // Dots here too: five to a column.
        for d in 0..5 {
            let lit = v * 5.0 > d as f32 + 0.15;
            let s = rect(area.x + i as f32 * step, area.bottom() - (d + 1) as f32 * 6.8, step - 2.2, 4.6);
            u.p.fill(s, 1.2, if lit { u.c.accent.mix(Color::WHITE, d as f32 * 0.08) } else { u.c.track.alpha(u.c.track.a * 0.7) });
        }
    }
}

fn picture(u: &mut Ui, gpu: &Gpu, key: &str, w: &Wallpaper, r: Rect, radius: f32, heard: &Heard) {
    let px = ((r.w * u.p.scale).round() as u32, (r.h * u.p.scale).round() as u32);
    let wide = u.st.screens.first().map_or(1920.0, |s| s.w as f32);
    if let Some(t) = u.pics.get(gpu, &u.st.lib, key, w, px, wide, heard, u.now) {
        u.p.texture(&t.tex, r, radius);
    }
}

/// The place of the own ones among the filters.
pub const MINE: usize = 3;
fn gallery(u: &mut Ui, gpu: &Gpu, pretend: &Heard, body: Rect) {
    let x = body.x + PAD;
    let w = body.w - 2.0 * PAD;
    u.text(tr("Gallery"), rect(x, 24.0, 300.0, 40.0), 26.0, 700, u.c.text);
    let add = tr("Add");
    let bw = u.button_width(add, true);
    u.button(rect(body.right() - PAD - bw, 74.0, bw, 34.0), Some(g::ADD), add, Look::Primary, Act::Import);
    let filters: Vec<(String, Act)> = [tr("All"), tr("Colour"), tr("Scenes"), tr("Mine"), tr("Favourites")].into_iter().enumerate().map(|(i, t)| (t.to_string(), Act::Filter(i))).collect();
    u.segments(x, 75.0, "filter", &filters, u.st.filter);
    if u.st.screens.len() > 1 {
        let mut all = vec![(tr("All screens").to_string(), Act::Screen(None))];
        all.extend(
            u.st.screens.iter().enumerate().map(|(i, s)| (if s.label.is_empty() { format!("{}", i + 1) } else { format!("{} · {}", i + 1, short(&s.label)) }, Act::Screen(Some(s.path.clone())))),
        );
        let on = all.iter().position(|a| a.1 == Act::Screen(u.st.screen.clone())).unwrap_or(0);
        let name = u.p.measure(tr("Gallery"), 26.0, 700);
        u.segments(x + name + 24.0, 29.0, "screens", &all, on);
    }
    let view = rect(body.x, 124.0, body.w, body.bottom() - 124.0);
    let shown: Vec<(String, String, bool, bool, Wallpaper)> =
        u.st.lib
            .all
            .iter()
            .filter(|e| match u.st.filter {
                1 | 2 => !e.own && matches!(e.w.source, Source::Scene(s) if s.coloured() == (u.st.filter == 1)),
                MINE => e.own,
                4 => u.st.cfg.favourites.contains(&e.id),
                _ => true,
            })
            .map(|e| (e.id.clone(), if e.own { e.w.name.clone() } else { named(&e.w.name) }, e.own, u.st.cfg.favourites.contains(&e.id), e.w.clone()))
            .collect();
    if shown.is_empty() {
        let (title, text) = if u.st.filter == MINE {
            (tr("Nothing of yours yet"), tr("Drop a picture, a GIF or a video here, or change one of ours."))
        } else {
            (tr("No favourites yet"), tr("The heart on a wallpaper puts it here."))
        };
        u.text_to(title, rect(view.x, view.cy() - 50.0, view.w, 30.0), 18.0, 600, u.c.text, Align::Center);
        u.text_to(text, rect(view.x, view.cy() - 18.0, view.w, 24.0), 14.0, 400, u.c.dim, Align::Center);
        return;
    }
    u.scrolled(Area::Gallery, view, |u, at| {
        const GAP: f32 = 18.0;
        let n = ((w + GAP) / (250.0 + GAP)).floor().max(1.0);
        let cw = ((w - (n - 1.0) * GAP) / n).floor();
        let ch = (cw * 9.0 / 16.0).round();
        for (i, (id, name, own, liked, wp)) in shown.iter().enumerate() {
            let (col, row) = (i as f32 % n, (i as f32 / n).floor());
            let r = rect(x + col * (cw + GAP), at.y + 6.0 + row * (ch + 52.0), cw, ch);
            if !u.p.sees(rect(r.x, r.y - 4.0, r.w, r.h + 48.0)) {
                continue;
            }
            card(u, gpu, pretend, r, id, name, *own, *liked, wp);
        }
        (shown.len() as f32 / n).ceil() * (ch + 52.0) + 16.0
    });
}
/// The first two words of what a monitor calls itself.
fn short(s: &str) -> String {
    s.split_whitespace().take(3).collect::<Vec<_>>().join(" ")
}

#[allow(clippy::too_many_arguments)]
fn card(u: &mut Ui, gpu: &Gpu, pretend: &Heard, r: Rect, id: &str, name: &str, own: bool, liked: bool, wp: &Wallpaper) {
    let act = Act::Show(id.into());
    let tools = [Act::Edit(id.into()), Act::Favour(id.into()), Act::Share(id.into()), Act::Delete(id.into())];
    let over = u.hovered(&act) || tools.iter().any(|t| u.hovered(t));
    let k = u.st.ease(&format!("card {id}"), if over { 1.0 } else { 0.0 }, u.now);
    let up = r.offset(0.0, -(3.0 * k * u.p.scale).round() / u.p.scale);
    // Under the pointer it shows what it would do, also when nothing plays.
    let real = u.st.heard.clone();
    let heard = if over && real.silent() { pretend } else { &real };
    picture(u, gpu, &format!("card {id}"), wp, up, 13.0, heard);
    let on = u.st.is_shown(id);
    if on {
        u.p.stroke(up.inset(-3.0, -3.0), 16.0, 2.5, u.c.accent);
        let b = rect(up.x + 10.0, up.y + 10.0, 24.0, 24.0);
        u.p.fill(b, 12.0, u.c.accent);
        u.p.icon(g::CHECK, b, 12.0, u.c.on_accent);
    } else {
        u.p.stroke(up, 13.0, 1.0, Color::WHITE.alpha(0.08 + 0.12 * k));
    }
    u.spot(r, act);
    let mut x = up.right() - 10.0;
    let shown: [(char, &'static str, bool); 4] =
        [(g::EDIT, tr("Edit"), over), (if liked { g::HEART_FULL } else { g::HEART }, tr("Favourite"), over || liked), (g::SHARE, tr("Save as a file"), over), (g::DELETE, tr("Delete"), over && own)];
    for ((glyph, tip, there), act) in shown.into_iter().zip(tools) {
        if !there {
            continue;
        }
        x -= 30.0;
        let b = rect(x, up.y + 10.0, 30.0, 30.0);
        let h = u.glow(&act);
        u.p.fill(b, 15.0, smooth_shapes::color::rgb(0x101014).alpha(0.62 + 0.25 * h));
        let red = liked && matches!(act, Act::Favour(_));
        u.p.icon(glyph, b, 13.0, if red { smooth_shapes::color::rgb(0xff6b8f) } else { Color::WHITE.alpha(0.85 + 0.15 * h) });
        u.spot_tip(b, act, Some(tip));
        x -= 6.0;
    }
    u.text(name, rect(r.x + 2.0, r.bottom() + 7.0, r.w - 4.0, 24.0), 13.5, if on { 700 } else { 500 }, u.c.text);
}

fn editor(u: &mut Ui, gpu: &Gpu, pretend: &Heard, body: Rect) {
    let Some(e) = &u.st.edit else { return };
    let (w, id) = (e.w.clone(), e.id.clone());
    let (can_undo, can_redo) = (!e.undo.is_empty(), !e.redo.is_empty());
    const PANEL: f32 = 330.0;
    let x = body.x + PAD;
    let left = body.w - PANEL - 3.0 * PAD;
    let name = if w.name.is_empty() { id.clone() } else { w.name.clone() };
    u.field(rect(x - 10.0, 24.0, (left + 10.0).min(420.0), 40.0), FieldId::Name, &name, 22.0, 700);

    let shape = u.st.screens.iter().find(|s| u.st.screen.as_ref().is_none_or(|p| *p == s.path)).map_or(16.0 / 9.0, |s| s.w as f32 / s.h as f32);
    let ph = (left / shape).min(body.h - 330.0).max(120.0);
    let pw = (ph * shape).min(left);
    let r = rect((x + (left - pw) / 2.0).round(), 78.0, pw.round(), ph.round());
    let real = u.st.heard.clone();
    let heard = if u.st.beat { pretend } else { &real };
    picture(u, gpu, "big", &w, r, 16.0, heard);
    u.p.stroke(r, 16.0, 1.0, Color::WHITE.alpha(0.10));

    let mut y = r.bottom() + 16.0;
    let mut at = x;
    let on = u.st.is_shown(&id);
    let t = if on { tr("On the desktop") } else { tr("Use as wallpaper") };
    let bw = u.button_width(t, true);
    u.button(rect(at, y, bw, 34.0), Some(if on { g::CHECK } else { g::SCREEN }), t, if on { Look::Normal } else { Look::Primary }, Act::Apply);
    at += bw + 8.0;
    let t = tr("Test beat");
    let bw = u.button_width(t, true);
    u.button(rect(at, y, bw, 34.0), Some(g::NOTE), t, if u.st.beat { Look::Primary } else { Look::Normal }, Act::Beat);
    at += bw + 8.0;
    for (glyph, act, tip, there) in [
        (g::UNDO, Act::Undo, tr("Undo"), can_undo),
        (g::REDO, Act::Redo, tr("Redo"), can_redo),
        (g::RESET, Act::Reset, tr("Back to the beginning"), true),
        (g::EXPORT, Act::Export, tr("Save as a picture"), true),
        (g::PICTURE, Act::Still, tr("Also as the still wallpaper of Windows"), true),
        (g::SHARE, Act::Share(id.clone()), tr("Save as a file"), true),
    ] {
        if there && at + 34.0 <= x + left {
            u.icon_button(rect(at, y, 34.0, 34.0), glyph, act, tip);
            at += 38.0;
        }
    }
    y += 50.0;
    u.text(tr("Choose the picture"), rect(x, y, left, 26.0), 15.0, 700, u.c.text);
    y += 32.0;
    shelf(u, gpu, heard, rect(x - 6.0, y, left + 18.0, body.bottom() - y), &w);
    u.st.divide = body.right() - PANEL - 2.0 * PAD;

    let panel = rect(body.right() - PANEL - PAD, 78.0, PANEL + PAD, body.bottom() - 78.0);
    u.scrolled(Area::Editor, panel, |u, at| {
        let mut y = at.y;
        for i in 0..u.st.editor.len() {
            y += u.section(Table::Editor, i, at.x, y, PANEL);
        }
        y - at.y + 12.0
    });
}

/// The pictures a wallpaper can be made from, each the way it would look with the settings there are.
fn shelf(u: &mut Ui, gpu: &Gpu, heard: &Heard, view: Rect, w: &Wallpaper) {
    // The one in use if it is a file, those with colours, the others, and what else the user has brought.
    let mut all: Vec<Source> = vec![];
    if let Source::File(_) = w.source {
        all.push(w.source.clone());
    }
    for coloured in [true, false] {
        all.extend(SCENES.iter().filter(|s| s.0.coloured() == coloured).map(|s| Source::Scene(s.0)));
    }
    for e in &u.st.lib.all {
        if matches!(e.w.source, Source::File(_)) && !all.contains(&e.w.source) {
            all.push(e.w.source.clone());
        }
    }
    u.scrolled(Area::Shelf, view, |u, at| {
        const GAP: f32 = 12.0;
        let wide = view.w - 18.0;
        let n = ((wide + GAP) / (138.0 + GAP)).floor().max(2.0);
        let cw = ((wide - (n - 1.0) * GAP) / n).floor();
        let ch = (cw * 9.0 / 16.0).round();
        let place = |i: usize| rect(at.x + 6.0 + (i as f32 % n) * (cw + GAP), at.y + 4.0 + (i as f32 / n).floor() * (ch + 30.0), cw, ch);
        let label = |u: &Ui, r: Rect, t: &str, on: bool| u.text_to(t, rect(r.x, r.bottom() + 4.0, r.w, 20.0), 12.0, if on { 700 } else { 400 }, if on { u.c.text } else { u.c.dim }, Align::Center);

        let r = place(0);
        let k = u.glow(&Act::ChangeFile);
        u.p.fill(r, 10.0, u.c.track.alpha(u.c.track.a * (0.7 + 0.7 * k)));
        u.p.stroke(r, 10.0, 1.0, u.c.text.alpha(0.14 + 0.2 * k));
        u.p.icon(g::ADD, r, 20.0, u.c.text);
        label(u, r, tr("A file of mine…"), false);
        u.spot(r, Act::ChangeFile);
        if std::mem::take(&mut u.st.reveal) {
            let row = all.iter().position(|s| *s == w.source).map_or(0.0, |i| ((i + 1) as f32 / n).floor());
            u.st.scroll.insert(Area::Shelf, Animated::new(row * (ch + 30.0)));
            u.st.stale = true;
        }
        for (i, s) in all.iter().enumerate() {
            let r = place(i + 1);
            if !u.p.sees(rect(r.x, r.y - 4.0, r.w, r.h + 28.0)) {
                continue;
            }
            let name = match s {
                Source::Scene(x) => SCENES.iter().find(|n| n.0 == *x).map_or("", |n| tr_static(n.1)).to_string(),
                Source::File(f) => f.rsplit(['\\', '/']).next().unwrap_or(f).to_string(),
            };
            let (on, act) = (*s == w.source, Act::Source(s.clone()));
            let k = u.glow(&act);
            picture(u, gpu, &format!("shelf {s:?}"), &w.made_from(s), r, 10.0, heard);
            if on {
                u.p.stroke(r.inset(-3.0, -3.0), 13.0, 2.5, u.c.accent);
            } else {
                u.p.stroke(r, 10.0, 1.0 + k, Color::WHITE.alpha(0.08 + 0.5 * k));
            }
            label(u, r, &name, on);
            u.spot(r, act);
        }
        ((all.len() + 1) as f32 / n).ceil() * (ch + 30.0) + 12.0
    });
}

/// Every program with sound, and whether the wallpaper moves to it. Returns how high it is.
fn programs(u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
    use dithpaper_core::hear::{counts, Program};
    let mut all = u.st.programs.clone();
    // Those that were switched off or on are here as well while they are closed, to change that again.
    for e in u.st.cfg.never.iter().chain(&u.st.cfg.always) {
        if !all.iter().any(|p| p.exe.eq_ignore_ascii_case(e)) {
            all.push(Program { exe: e.clone(), name: e.trim_end_matches(".exe").to_string(), ..Default::default() });
        }
    }
    const ROW: f32 = 46.0;
    let about = tr("Switch off what the wallpaper should not move to.");
    let h = 76.0 + all.len().max(1) as f32 * ROW + 8.0;
    let r = rect(x, y, w, h);
    u.card(r, 14.0);
    u.text(tr("Programs"), rect(x + 16.0, y + 4.0, w - 32.0, 40.0), 14.5, 700, u.c.text);
    u.text(about, rect(x + 16.0, y + 38.0, w - 32.0, 24.0), 13.0, 400, u.c.dim);
    if all.is_empty() {
        u.text(tr("No program has sound at the moment."), rect(x + 16.0, y + 72.0, w - 32.0, ROW), 13.0, 400, u.c.faint);
    }
    for (i, p) in all.iter().enumerate() {
        let row = rect(x, y + 72.0 + i as f32 * ROW, w, ROW);
        let (on, act) = (counts(&u.st.cfg, p), Act::Program(p.exe.clone()));
        let k = u.glow(&act);
        u.p.fill(row.inset(6.0, 2.0), 10.0, u.c.glow.alpha(u.c.glow.a * k));
        let dot = if p.playing && on { u.c.accent } else { u.c.track.alpha(u.c.track.a * 2.0) };
        u.p.circle(x + 22.0, row.cy(), 4.0, dot);
        u.text(&p.name, rect(x + 38.0, row.y + 4.0, w - 110.0, 20.0), 13.5, 600, if on { u.c.text } else { u.c.dim });
        let what = match (p.playing, p.player) {
            (true, true) => tr("Playing music or a video"),
            (true, false) => tr("Has sound, but is no player"),
            (false, _) => tr("Quiet now"),
        };
        u.text(what, rect(x + 38.0, row.y + 23.0, w - 110.0, 18.0), 12.0, 400, u.c.faint);
        u.switch(row.right() - 16.0, row.cy(), on, act.clone());
        u.spot(row, act);
    }
    h
}

fn settings(u: &mut Ui, body: Rect) {
    u.text(tr("Settings"), rect(body.x + PAD, 24.0, 300.0, 40.0), 26.0, 700, u.c.text);
    let view = rect(body.x, 78.0, body.w, body.bottom() - 78.0);
    u.scrolled(Area::Settings, view, |u, at| {
        let w = (body.w - 2.0 * PAD).min(620.0);
        let x = at.x + PAD;
        let mut y = at.y;
        for i in 0..u.st.settings.len() {
            y += u.section(Table::Settings, i, x, y, w);
            // Right below the section about music.
            if i == 0 && u.st.cfg.listen {
                y += programs(u, x, y, w) + 12.0;
            }
        }
        let r = rect(x, y, w, 128.0);
        u.card(r, 14.0);
        u.text(tr("In Windows"), rect(x + 16.0, y, w - 32.0, 48.0), 14.5, 700, u.c.text);
        u.text(tr("Start with Windows"), rect(x + 16.0, y + 44.0, w - 80.0, 34.0), 13.0, 400, u.c.dim);
        u.switch(r.right() - 16.0, y + 61.0, u.st.autostart, Act::Autostart);
        u.spot(rect(x, y + 44.0, w, 34.0), Act::Autostart);
        let mut bx = x + 16.0;
        let mut all = vec![(tr("Open the folder"), Act::Folder), (tr("Read the files again"), Act::Reload)];
        if !u.st.installed {
            all.push((tr("Install"), Act::Install));
        }
        for (t, act) in all {
            let bw = u.button_width(t, false);
            u.button(rect(bx, y + 84.0, bw, 32.0), None, t, Look::Normal, act);
            bx += bw + 8.0;
        }
        y + 128.0 + 24.0 - at.y
    });
}

pub const HOME: &str = "https://github.com/BoldRobb/dithpaper";
fn about(u: &mut Ui, body: Rect) {
    u.text(tr("About"), rect(body.x + PAD, 24.0, 300.0, 40.0), 26.0, 700, u.c.text);
    let (x, w) = (body.x + PAD, (body.w - 2.0 * PAD).min(620.0));
    let mut y = 78.0;
    u.pics_logo(rect(x, y, 72.0, 72.0));
    u.text("Dithpaper", rect(x + 90.0, y + 8.0, 300.0, 30.0), 22.0, 700, u.c.text);
    u.text(&format!("{} {}", tr("Version"), env!("CARGO_PKG_VERSION")), rect(x + 90.0, y + 38.0, 300.0, 24.0), 14.0, 400, u.c.dim);
    y += 96.0;
    for t in [
        tr("Wallpapers made of dots that move with your music. Everything happens on this computer: nothing is recorded, nothing is sent, and there is no account."),
        tr("Free software under the GNU GPL, version 3. It is built on parts of Smooth, a shell for Windows 11: its painter, its springs, its colours, and the way it listens."),
        tr("The wallpaper of Windows is never touched. Close Dithpaper and it is there again."),
    ] {
        y += u.para(t, rect(x, y, w, 0.0), 14.0, u.c.dim) + 12.0;
    }
    let mut bx = x;
    for (t, link) in [(tr("Source code"), HOME), ("Smooth", "https://github.com/fursonek/smooth"), (tr("Licence"), "https://www.gnu.org/licenses/gpl-3.0.html")] {
        let bw = u.button_width(t, false);
        u.button(rect(bx, y + 6.0, bw, 34.0), None, t, Look::Normal, Act::Link(link));
        bx += bw + 8.0;
    }
}

fn popup(u: &mut Ui, a: Rect) {
    let sheet = |u: &mut Ui, r: Rect| {
        // Whatever is clicked beside it closes it.
        u.spot(a, Act::Dismiss);
        for i in 0..6 {
            u.p.fill(r.inset(-(i as f32) * 2.0, -(i as f32) * 2.0).offset(0.0, 4.0), 14.0 + i as f32 * 2.0, Color::BLACK.alpha(0.05));
        }
        u.p.fill(r, 14.0, u.c.solid);
        u.p.stroke(r, 14.0, 1.0, u.c.line.alpha(0.16));
        u.spot(r, Act::Nothing);
    };
    match &u.st.popup {
        None => {}
        Some(Popup::List(p, near)) => {
            let (p, near) = (*p, *near);
            let Some(View::Pick(options, on)) = u.st.view(p) else { return };
            let wide = options.iter().map(|o| u.p.measure(tr_static(o), 13.0, 600)).fold(0.0, f32::max) + 58.0;
            let w = wide.max(near.w).min(a.w - 24.0);
            let h = options.len() as f32 * 32.0 + 12.0;
            // Below the button, or above it where there is no room.
            let y = if near.bottom() + 6.0 + h < a.h - 8.0 { near.bottom() + 6.0 } else { (near.y - 6.0 - h).max(8.0) };
            let r = rect((near.right() - w).max(8.0), y, w, h);
            sheet(u, r);
            for (i, o) in options.iter().enumerate() {
                let b = rect(r.x + 6.0, r.y + 6.0 + i as f32 * 32.0, r.w - 12.0, 32.0);
                let act = Act::Choose(p, i);
                let k = u.glow(&act);
                u.p.fill(b, 9.0, u.c.track.alpha(u.c.track.a * k));
                if i == on {
                    u.p.icon(g::CHECK, rect(b.x + 6.0, b.y, 20.0, b.h), 12.0, u.c.accent);
                }
                u.text(tr_static(o), rect(b.x + 32.0, b.y, b.w - 38.0, b.h), 13.0, if i == on { 600 } else { 400 }, u.c.text);
                u.spot(b, act);
            }
        }
        Some(Popup::Ink { at, near, hsv }) => {
            let (at, near, hsv) = (*at, *near, *hsv);
            let spare = u.st.edit.as_ref().is_some_and(|e| e.w.look.palette.len() > 2);
            let (w, h) = (260.0, 262.0);
            let y = if near.bottom() + 8.0 + h < a.h - 8.0 { near.bottom() + 8.0 } else { (near.y - 8.0 - h).max(8.0) };
            let r = rect(near.x.min(a.w - w - 12.0), y, w, h);
            sheet(u, r);
            let s = rect(r.x + 14.0, r.y + 14.0, w - 28.0, 150.0);
            u.p.fill_gradient(s, 8.0, &[(0.0, Color::WHITE), (1.0, from_hsv([hsv[0], 1.0, 1.0]))], true);
            u.p.fill_gradient(s, 8.0, &[(0.0, Color::BLACK.alpha(0.0)), (1.0, Color::BLACK)], false);
            let (px, py) = (s.x + hsv[1] * s.w, s.bottom() - hsv[2] * s.h);
            u.p.circle(px, py, 8.0, Color::WHITE);
            u.p.circle(px, py, 6.0, from_hsv(hsv));
            u.spot(s, Act::Shade);
            let l = rect(s.x, s.bottom() + 14.0, s.w, 14.0);
            let stops: Vec<(f32, Color)> = (0..=6).map(|i| (i as f32 / 6.0, from_hsv([i as f32 / 6.0, 1.0, 1.0]))).collect();
            u.p.fill_gradient(l, 7.0, &stops, true);
            u.p.circle(l.x + 7.0 + hsv[0] * (l.w - 14.0), l.cy(), 9.0, Color::WHITE);
            u.p.circle(l.x + 7.0 + hsv[0] * (l.w - 14.0), l.cy(), 7.0, from_hsv([hsv[0], 1.0, 1.0]));
            u.spot(l.inset(0.0, -5.0), Act::Hue);
            let y = l.bottom() + 16.0;
            u.field(rect(s.x, y, 92.0, 34.0), FieldId::Hex, &from_hsv(hsv).hex(), 14.0, 600);
            u.icon_button(rect(s.x + 97.0, y, 34.0, 34.0), g::DROPPER, Act::Dropper, tr("Take a colour from the screen"));
            if let (Tint::Palette(i), true) = (at, spare) {
                let bw = 34.0;
                u.icon_button(rect(s.right() - bw, y, bw, 34.0), g::DELETE, Act::InkRemove(i), tr("Remove"));
            }
        }
    }
}

fn toast(u: &mut Ui, a: Rect) {
    let Some((text, since)) = &u.st.toast else { return };
    let t = u.now.saturating_duration_since(*since).as_secs_f32();
    let k = (t / 0.18).min(1.0) * ((3.9 - t) / 0.3).clamp(0.0, 1.0);
    let text = text.clone();
    let w = (u.p.measure(&text, 13.5, 600) + 40.0).min(a.w - SIDE - 40.0);
    let r = rect(SIDE + (a.w - SIDE - w) / 2.0, a.h - 24.0 - 40.0 * k, w, 40.0);
    u.p.fill(r, 20.0, u.c.solid.mix(u.c.text.alpha(1.0), 0.10).alpha(k));
    u.p.stroke(r, 20.0, 1.0, u.c.line.alpha(0.16 * k));
    u.text_to(&text, r.inset(16.0, 0.0), 13.5, 600, u.c.text.alpha(k), Align::Center);
}

fn tip(u: &mut Ui, a: Rect) {
    // Only for somebody who waits for it.
    let Some(act) = &u.st.hover else { return };
    if u.st.pressed.is_some() || u.now.saturating_duration_since(u.st.since).as_millis() < 450 {
        return;
    }
    let Some((r, t)) = u.spots.iter().find(|s| s.act == *act).and_then(|s| Some((s.r, s.tip?))) else { return };
    let w = u.p.measure(t, 12.5, 400) + 20.0;
    let y = if r.bottom() + 36.0 < a.h { r.bottom() + 6.0 } else { r.y - 34.0 };
    let b = rect((r.cx() - w / 2.0).clamp(6.0, a.w - w - 6.0), y, w, 28.0);
    u.p.fill(b, 8.0, u.c.solid.mix(u.c.text.alpha(1.0), 0.08));
    u.p.stroke(b, 8.0, 1.0, u.c.line.alpha(0.16));
    u.text_to(t, b, 12.5, 400, u.c.text, Align::Center);
}

//! The wallpapers and palettes that come with the program. All of them are drawn by the shader, so there is no picture here
//! that belongs to somebody else.
use crate::wallpaper::*;

/// Shown by a fresh copy, and wherever a wallpaper is missing.
pub const FIRST: &str = "violet-haze";

fn new(name: &str, scene: Scene, inks_: &[u32], change: impl FnOnce(&mut Wallpaper)) -> Wallpaper {
    let mut w = Wallpaper { name: name.into(), source: Source::Scene(scene), ..Default::default() };
    w.look.palette = inks(inks_);
    change(&mut w);
    w
}

fn colour(name: &str, scene: Scene, cell: f32, levels: f32, change: impl FnOnce(&mut Wallpaper)) -> Wallpaper {
    let mut w = Wallpaper { name: name.into(), source: Source::Scene(scene), ..Default::default() };
    (w.look.paint, w.look.cell, w.look.levels) = (Paint::Original, cell, levels);
    w.waves.amount = 0.5;
    change(&mut w);
    w
}

pub fn all() -> Vec<(&'static str, Wallpaper)> {
    vec![
        ("violet-haze", new("Violet haze", Scene::Haze, &[0x07020f, 0x2a0d57, 0x5b23a8, 0xa468e6], |w| w.waves.amount = 0.7)),
        ("colour-mist", colour("Colour mist", Scene::Mist, 4.0, 4.0, |w| w.waves.amount = 0.7)),
        ("ember", colour("Ember", Scene::Ember, 3.0, 5.0, |w| w.waves.from = From::Bottom)),
        ("tubes", colour("Glowing tubes", Scene::Tubes, 3.0, 5.0, |w| w.pulse.bass = 0.6)),
        ("echo", colour("Echo", Scene::Echo, 3.0, 5.0, |w| w.waves.from = From::Left)),
        ("orbs", colour("Orbs", Scene::Orbs, 4.0, 4.0, |_| {})),
        ("moons", colour("Two moons", Scene::Moons, 3.0, 5.0, |w| w.look.glow = 0.15)),
        ("ribbons", colour("Ribbons", Scene::Ribbons, 4.0, 4.0, |w| w.waves.from = From::Left)),
        ("lamp", colour("Lamp", Scene::Lamp, 3.0, 5.0, |w| w.waves.from = From::Top)),
        ("prisms", colour("Prisms", Scene::Prisms, 3.0, 5.0, |_| {})),
        (
            "aura",
            colour("Aura", Scene::Aura, 5.0, 4.0, |w| {
                w.look.shape = Shape::Round;
                w.pulse.zoom = 0.3;
            }),
        ),
        ("spectrum", colour("Spectrum", Scene::Spectrum, 3.0, 5.0, |w| w.pulse.bass = 0.5)),
        ("capsules", colour("Capsules", Scene::Capsules, 3.0, 5.0, |w| w.waves.from = From::Top)),
        ("hoop", colour("Hoop", Scene::Hoop, 4.0, 4.0, |w| w.pulse.zoom = 0.4)),
        ("oil", colour("Oil", Scene::Oil, 3.0, 4.0, |w| w.look.pattern = Pattern::BlueNoise)),
        ("well", colour("Well", Scene::Well, 3.0, 4.0, |w| w.waves.y = -0.2)),
        ("relief", colour("Relief", Scene::Relief, 3.0, 5.0, |w| w.look.glow = 0.2)),
        (
            "shock-wave",
            new("Shock wave", Scene::Haze, &[0x04030a, 0x150a30, 0x35186b, 0x6a3ab4], |w| {
                w.look.cell = 3.0;
                (w.waves.form, w.waves.points, w.waves.depth, w.waves.spin) = (Front::Peaks, 9.0, 0.8, 0.2);
                (w.waves.line, w.waves.rings, w.waves.gap) = (0.5, 2.0, 0.1);
                (w.waves.amount, w.waves.reach) = (1.0, 0.9);
                (w.waves.tint, w.waves.colour) = (0.9, inks(&[0x4fe0ff])[0]);
            }),
        ),
        (
            "corona",
            new("Corona", Scene::Eclipse, &[0x060304, 0x4a1410, 0xe0602a, 0xffe2b0], |w| {
                w.look.cell = 3.0;
                w.look.glow = 0.3;
                w.waves.on = false;
                w.bars.on = true;
                (w.bars.edge, w.bars.style, w.bars.count, w.bars.gap) = (Edge::Ring, Style::Peaks, 72.0, 0.1);
                (w.bars.height, w.bars.radius, w.bars.spin) = (0.24, 0.24, 0.1);
                (w.bars.own, w.bars.colour) = (true, inks(&[0xffa63d])[0]);
            }),
        ),
        (
            "event-horizon",
            new("Event horizon", Scene::BlackHole, &[0x050208, 0x4a1238, 0xd8452e, 0xffd9a0], |w| {
                w.look.cell = 3.0;
                w.look.glow = 0.35;
                w.pulse.bass = 0.6;
            }),
        ),
        (
            "ringed-planet",
            new("Ringed planet", Scene::Planet, &[0x06060a, 0x3a3a48, 0xe8e6e0], |w| {
                w.look.cell = 3.0;
                w.waves.amount = 0.5;
            }),
        ),
        (
            "night-city",
            new("Night city", Scene::City, &[0x070414, 0x2b1a5e, 0x8a3fd0, 0xff8ad8], |w| {
                w.bars.on = true;
                w.bars.height = 0.3;
                w.bars.strength = 0.6;
            }),
        ),
        (
            "neon-sunset",
            new("Neon sunset", Scene::Sunset, &[0x0b0320, 0x5c1a78, 0xe8387c, 0xffc46b], |w| {
                w.waves.from = From::Bottom;
                w.look.glow = 0.25;
            }),
        ),
        (
            "aurora",
            new("Aurora", Scene::Aurora, &[0x030a12, 0x0c3a44, 0x1f9a7a, 0xb6f5c8], |w| {
                w.waves.from = From::Left;
                w.water.on = true;
                w.water.amount = 0.2;
            }),
        ),
        (
            "dunes",
            new("Dunes", Scene::Dunes, &[0x0d0706, 0x55271a, 0xb8653a, 0xf0c890], |w| {
                w.look.pattern = Pattern::BlueNoise;
                w.look.cell = 3.0;
                w.waves.from = From::Left;
            }),
        ),
        (
            "deep-ocean",
            new("Deep ocean", Scene::Ocean, &[0x020610, 0x0b2a55, 0x2a78b8, 0xd6f0ff], |w| {
                w.waves.from = From::Bottom;
                w.waves.amount = 0.8;
            }),
        ),
        (
            "nebula",
            new("Nebula", Scene::Nebula, &[0x04030a, 0x3a1560, 0xb0306a, 0xf6b8c8], |w| {
                w.look.pattern = Pattern::BlueNoise;
                w.look.glow = 0.3;
            }),
        ),
        (
            "tunnel",
            new("Tunnel", Scene::Tunnel, &[0x030303, 0x1c4a34, 0x5ce090], |w| {
                w.look.pattern = Pattern::Bayer8;
                w.waves.speed = 1.6;
                w.motion.push = 1.4;
            }),
        ),
        (
            "night-bloom",
            new("Night bloom", Scene::Bloom, &[0x070208, 0x6a1a4a, 0xe06a90, 0xffeadf], |w| {
                w.pulse.zoom = 0.4;
                w.look.cell = 3.0;
            }),
        ),
        (
            "eclipse",
            new("Eclipse", Scene::Eclipse, &[0x040404, 0x4a3414, 0xe0a030, 0xfff4d0], |w| {
                w.look.glow = 0.5;
                w.pulse.bass = 0.7;
                w.waves.amount = 0.8;
            }),
        ),
        (
            "ink",
            new("Ink", Scene::Smoke, &[0x08080a, 0x54545c, 0xececec], |w| {
                w.look.pattern = Pattern::Size;
                w.look.shape = Shape::Round;
                w.look.cell = 7.0;
            }),
        ),
        ("blue-peaks", new("Blue peaks", Scene::Peaks, &[0x050814, 0x1c2f66, 0x5f86c8, 0xe4eefc], |w| w.look.cell = 3.0)),
        (
            "terminal",
            new("Terminal", Scene::Haze, &[0x020802, 0x0c5a24, 0x4cff7a], |w| {
                w.look.shape = Shape::Letters;
                w.look.cell = 14.0;
                w.look.glow = 0.3;
            }),
        ),
        (
            "equaliser",
            new("Equaliser in dots", Scene::Haze, &[0x06040c, 0x331a66, 0x8a4be0, 0xff7ac0], |w| {
                w.look.shape = Shape::Round;
                w.look.cell = 10.0;
                w.look.gap = 0.25;
                w.look.brightness = -0.25;
                w.bars.on = true;
                w.bars.edge = Edge::Both;
                w.bars.height = 0.32;
            }),
        ),
    ]
}

/// How the scenes are called.
pub const SCENES: &[(Scene, &str)] = &[
    (Scene::Haze, "Haze"),
    (Scene::Planet, "Planet"),
    (Scene::BlackHole, "Black hole"),
    (Scene::Dunes, "Dunes"),
    (Scene::Sunset, "Sunset"),
    (Scene::Nebula, "Nebula"),
    (Scene::Tunnel, "Tunnel"),
    (Scene::Aurora, "Aurora"),
    (Scene::City, "City"),
    (Scene::Ocean, "Ocean"),
    (Scene::Bloom, "Flower"),
    (Scene::Eclipse, "Eclipse"),
    (Scene::Smoke, "Ink"),
    (Scene::Peaks, "Mountains"),
    (Scene::Mist, "Colour mist"),
    (Scene::Orbs, "Orbs"),
    (Scene::Spectrum, "Spectrum"),
    (Scene::Tubes, "Glowing tubes"),
    (Scene::Ribbons, "Ribbons"),
    (Scene::Ember, "Ember"),
    (Scene::Capsules, "Capsules"),
    (Scene::Oil, "Oil"),
    (Scene::Moons, "Two moons"),
    (Scene::Echo, "Echo"),
    (Scene::Hoop, "Hoop"),
    (Scene::Lamp, "Lamp"),
    (Scene::Well, "Well"),
    (Scene::Relief, "Relief"),
    (Scene::Prisms, "Prisms"),
    (Scene::Aura, "Aura"),
];

/// Colours to start from, dark to light.
pub const PALETTES: &[&[u32]] = &[
    &[0x07020f, 0x2a0d57, 0x5b23a8, 0xa468e6],
    &[0x050505, 0xf2f2f2],
    &[0x0e0620, 0xe8336d, 0xd8fbff],
    &[0x0f380f, 0x306230, 0x8bac0f, 0x9bbc0f],
    &[0x0b0320, 0x5c1a78, 0xe8387c, 0xffc46b],
    &[0x020610, 0x0b2a55, 0x2a78b8, 0xd6f0ff],
    &[0x040404, 0x4a3414, 0xe0a030, 0xfff4d0],
    &[0x030a12, 0x0c3a44, 0x1f9a7a, 0xb6f5c8],
    &[0x0d0706, 0x55271a, 0xb8653a, 0xf0c890],
    &[0x070208, 0x6a1a4a, 0xe06a90, 0xffeadf],
    &[0x020802, 0x0c5a24, 0x4cff7a],
    &[0x120808, 0x7a1414, 0xff4a2a],
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_we_ship_is_in_order() {
        let all = all();
        assert!(all.iter().any(|w| w.0 == FIRST));
        for (i, (id, w)) in all.iter().enumerate() {
            assert!(!all[..i].iter().any(|o| o.0 == *id), "{id} is there twice");
            if let Source::Scene(s) = w.source {
                assert!(SCENES.iter().any(|x| x.0 == s), "{id} shows a scene that cannot be chosen");
            }
            let mut t = w.clone();
            t.tidy();
            assert_eq!(&t, w, "{id} is out of range");
        }
        for p in PALETTES {
            let l: Vec<f32> = p.iter().map(|c| smooth_shapes::color::rgb(*c).luminance()).collect();
            assert!((2..=MOST_INKS).contains(&p.len()) && l.is_sorted(), "{p:x?} does not run from dark to light");
        }
    }
}

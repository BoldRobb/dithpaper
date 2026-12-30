//! Everything that can be set, as a list. The window draws it, files are checked against it and the documentation is
//! made from it, so a new setting is one entry here and a field in its struct.
use crate::config::{Config, Hear, Language, Pause, Theme};
use crate::wallpaper::*;

pub enum Kind<T: 'static> {
    Slider {
        min: f32,
        max: f32,
        step: f32,
        unit: Unit,
        get: fn(&T) -> f32,
        set: fn(&mut T, f32),
    },
    Pick {
        options: &'static [&'static str],
        get: fn(&T) -> usize,
        set: fn(&mut T, usize),
    },
    Switch {
        get: fn(&T) -> bool,
        set: fn(&mut T, bool),
    },
    Text {
        get: fn(&T) -> &str,
        set: fn(&mut T, String),
    },
    /// The colours of a wallpaper; drawn in a way of its own.
    Inks,
    /// A single one.
    Ink {
        get: fn(&T) -> Ink,
        set: fn(&mut T, Ink),
    },
    /// The colour of the program; a row of its own as well.
    Accent,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Percent,
    /// From -100 to 100.
    Signed,
    Pixels,
    Count,
    Times,
    Minutes,
    Frames,
}
impl Unit {
    pub fn show(self, v: f32) -> String {
        match self {
            Unit::Percent => format!("{:.0} %", v * 100.0),
            Unit::Signed => format!("{:+.0}", v * 100.0).replace("+0", "0").replace("-0", "0"),
            Unit::Pixels => format!("{v:.0} px"),
            Unit::Count => format!("{v:.0}"),
            Unit::Times => format!("{v:.2}×"),
            Unit::Minutes => format!("{v:.0} min"),
            Unit::Frames => format!("{v:.0} fps"),
        }
    }
}

pub struct Control<T: 'static> {
    /// Where it stands in the file.
    pub key: &'static str,
    pub label: &'static str,
    pub kind: Kind<T>,
    /// Whether it means anything at the moment.
    pub when: fn(&T) -> bool,
}
/// How something that is on or off is read and changed.
pub type OnOff<T> = (fn(&T) -> bool, fn(&mut T, bool));
pub struct Section<T: 'static> {
    pub title: &'static str,
    /// A section that can be switched off as a whole.
    pub switch: Option<OnOff<T>>,
    pub controls: Vec<Control<T>>,
}

macro_rules! slider {
    ($key:literal, $label:literal, $min:expr, $max:expr, $step:expr, $unit:ident, $($f:ident).+) => {
        slider!($key, $label, $min, $max, $step, $unit, $($f).+, |_| true)
    };
    ($key:literal, $label:literal, $min:expr, $max:expr, $step:expr, $unit:ident, $($f:ident).+, $when:expr) => {
        Control { key: $key, label: $label, when: $when, kind: Kind::Slider { min: $min, max: $max, step: $step, unit: Unit::$unit, get: |t| t.$($f).+, set: |t, v| t.$($f).+ = v } }
    };
}
macro_rules! pick {
    ($key:literal, $label:literal, $kind:ident, $($f:ident).+) => {
        pick!($key, $label, $kind, $($f).+, |_| true)
    };
    ($key:literal, $label:literal, $kind:ident, $($f:ident).+, $when:expr) => {
        Control { key: $key, label: $label, when: $when, kind: Kind::Pick { options: $kind::LABELS, get: |t| t.$($f).+.index(), set: |t, i| t.$($f).+ = $kind::at(i) } }
    };
}
macro_rules! switch {
    ($key:literal, $label:literal, $($f:ident).+) => {
        switch!($key, $label, $($f).+, |_| true)
    };
    ($key:literal, $label:literal, $($f:ident).+, $when:expr) => {
        Control { key: $key, label: $label, when: $when, kind: Kind::Switch { get: |t| t.$($f).+, set: |t, v| t.$($f).+ = v } }
    };
}

macro_rules! ink {
    ($key:literal, $label:literal, $($f:ident).+, $when:expr) => {
        Control { key: $key, label: $label, when: $when, kind: Kind::Ink { get: |t| t.$($f).+, set: |t, v| t.$($f).+ = v } }
    };
}

/// The page of one wallpaper.
pub fn editor() -> Vec<Section<Wallpaper>> {
    let file = |w: &Wallpaper| w.source.kind() != crate::wallpaper::Kind::Scene;
    let moving = |w: &Wallpaper| matches!(w.source.kind(), crate::wallpaper::Kind::Gif | crate::wallpaper::Kind::Video);
    let shaped = |w: &Wallpaper| w.waves.on && w.waves.form != Front::Round;
    let ring = |w: &Wallpaper| w.bars.edge == Edge::Ring;
    vec![
        Section {
            title: "Dots",
            switch: None,
            controls: vec![
                slider!("look.cell", "Size", 1.0, 32.0, 1.0, Pixels, look.cell),
                slider!("look.gap", "Space between", 0.0, 0.8, 0.01, Percent, look.gap, |w| w.look.shape != Shape::Letters),
                pick!("look.shape", "Shape", Shape, look.shape),
                Control {
                    key: "look.letters",
                    label: "Letters, from empty to full",
                    when: |w| w.look.shape == Shape::Letters,
                    kind: Kind::Text { get: |w| &w.look.letters, set: |w, t| w.look.letters = t },
                },
                pick!("look.pattern", "Pattern", Pattern, look.pattern, |w| w.look.shape != Shape::Letters),
                slider!("look.spread", "Dithering", 0.0, 1.0, 0.01, Percent, look.spread, |w| w.look.shape != Shape::Letters && w.look.pattern != Pattern::Size),
            ],
        },
        Section {
            title: "Colour",
            switch: None,
            controls: vec![
                pick!("look.paint", "Colours", Paint, look.paint),
                Control { key: "look.palette", label: "From dark to light", when: |w| w.look.paint == Paint::Palette, kind: Kind::Inks },
                slider!("look.levels", "Steps", 2.0, 16.0, 1.0, Count, look.levels, |w| w.look.paint == Paint::Original),
                slider!("look.brightness", "Brightness", -1.0, 1.0, 0.01, Signed, look.brightness),
                slider!("look.contrast", "Contrast", 0.0, 3.0, 0.01, Percent, look.contrast),
                slider!("look.gamma", "Gamma", 0.2, 4.0, 0.01, Times, look.gamma),
                slider!("look.saturation", "Saturation", 0.0, 2.0, 0.01, Percent, look.saturation, |w| w.look.paint == Paint::Original),
                switch!("look.invert", "Exchange light and dark", look.invert),
                slider!("look.glow", "Glow", 0.0, 1.0, 0.01, Percent, look.glow),
                slider!("look.vignette", "Darker edges", 0.0, 1.0, 0.01, Percent, look.vignette),
            ],
        },
        Section {
            title: "Picture",
            switch: None,
            controls: vec![
                pick!("look.fit", "Size on the screen", Fit, look.fit, file),
                slider!("look.zoom", "Zoom", 0.25, 5.0, 0.01, Times, look.zoom),
                slider!("look.x", "Sideways", -1.0, 1.0, 0.01, Signed, look.x),
                slider!("look.y", "Up and down", -1.0, 1.0, 0.01, Signed, look.y),
                slider!("look.soften", "Soften", 0.0, 1.0, 0.01, Percent, look.soften, file),
            ],
        },
        Section {
            title: "Waves",
            switch: Some((|w| w.waves.on, |w, v| w.waves.on = v)),
            controls: vec![
                slider!("waves.amount", "Strength", 0.0, 1.5, 0.01, Percent, waves.amount),
                slider!("waves.speed", "Speed", 0.2, 3.0, 0.01, Times, waves.speed),
                slider!("waves.width", "Softness", 0.0, 1.0, 0.01, Percent, waves.width),
                slider!("waves.reach", "Reach", 0.0, 1.0, 0.01, Percent, waves.reach),
                pick!("waves.from", "They come from", From, waves.from),
                slider!("waves.x", "Point, sideways", -1.0, 1.0, 0.01, Signed, waves.x, |w| w.waves.from == From::Centre),
                slider!("waves.y", "Point, up and down", -1.0, 1.0, 0.01, Signed, waves.y, |w| w.waves.from == From::Centre),
                slider!("waves.bend", "Bends the picture", 0.0, 1.0, 0.01, Percent, waves.bend),
                slider!("waves.tint", "Colour of their own", 0.0, 1.0, 0.01, Percent, waves.tint),
                ink!("waves.colour", "Colour of the waves", waves.colour, |w| w.waves.tint > 0.0),
            ],
        },
        Section {
            title: "Shape of the waves",
            switch: None,
            controls: vec![
                pick!("waves.form", "Outline", Front, waves.form, |w| w.waves.on),
                slider!("waves.points", "How many", 3.0, 32.0, 1.0, Count, waves.points, shaped),
                slider!("waves.depth", "How pointed", 0.0, 1.0, 0.01, Percent, waves.depth, shaped),
                slider!("waves.turn", "Turned", -0.5, 0.5, 0.01, Signed, waves.turn, shaped),
                slider!("waves.twist", "Twisted", -1.0, 1.0, 0.01, Signed, waves.twist, shaped),
                slider!("waves.spin", "Turns with the music", -1.0, 1.0, 0.01, Signed, waves.spin, shaped),
                slider!("waves.line", "Thin lines", 0.0, 1.0, 0.01, Percent, waves.line, |w| w.waves.on),
                slider!("waves.rings", "Waves for each beat", 1.0, 6.0, 1.0, Count, waves.rings, |w| w.waves.on),
                slider!("waves.gap", "Space between them", 0.02, 0.3, 0.01, Percent, waves.gap, |w| w.waves.on && w.waves.rings > 1.0),
            ],
        },
        Section {
            title: "Pulse",
            switch: Some((|w| w.pulse.on, |w, v| w.pulse.on = v)),
            controls: vec![
                slider!("pulse.bass", "Bass lights up", 0.0, 1.0, 0.01, Percent, pulse.bass),
                slider!("pulse.sparkle", "Treble lets dots go", 0.0, 1.0, 0.01, Percent, pulse.sparkle),
                slider!("pulse.zoom", "Bass comes closer", 0.0, 1.0, 0.01, Percent, pulse.zoom),
            ],
        },
        Section {
            title: "Water",
            switch: Some((|w| w.water.on, |w, v| w.water.on = v)),
            controls: vec![
                slider!("water.amount", "Strength", 0.0, 1.0, 0.01, Percent, water.amount),
                slider!("water.scale", "Length of the waves", 0.0, 1.0, 0.01, Percent, water.scale),
                slider!("water.speed", "Speed", 0.0, 2.0, 0.01, Times, water.speed),
            ],
        },
        Section {
            title: "Equaliser",
            switch: Some((|w| w.bars.on, |w, v| w.bars.on = v)),
            controls: vec![
                pick!("bars.style", "Drawn as", Style, bars.style),
                pick!("bars.edge", "Edge", Edge, bars.edge),
                slider!("bars.radius", "Size of the ring", 0.0, 0.5, 0.01, Percent, bars.radius, ring),
                slider!("bars.x", "Point, sideways", -1.0, 1.0, 0.01, Signed, bars.x, ring),
                slider!("bars.y", "Point, up and down", -1.0, 1.0, 0.01, Signed, bars.y, ring),
                slider!("bars.spin", "Turns with the music", -1.0, 1.0, 0.01, Signed, bars.spin, ring),
                slider!("bars.count", "How many", 4.0, 128.0, 1.0, Count, bars.count, |w| !matches!(w.bars.style, Style::Hills | Style::Line)),
                slider!("bars.height", "Height", 0.02, 0.6, 0.01, Percent, bars.height),
                slider!("bars.gap", "Space between", 0.0, 0.8, 0.01, Percent, bars.gap, |w| !matches!(w.bars.style, Style::Hills | Style::Line)),
                slider!("bars.strength", "Strength", 0.0, 1.0, 0.01, Percent, bars.strength),
                switch!("bars.mirror", "Bass in the middle", bars.mirror),
                switch!("bars.own", "Colour of its own", bars.own),
                ink!("bars.colour", "Colour of the equaliser", bars.colour, |w| w.bars.own),
            ],
        },
        Section {
            title: "Movement",
            switch: None,
            controls: vec![
                pick!("motion.idle", "Without music", Idle, motion.idle, |w| !matches!(w.source.kind(), crate::wallpaper::Kind::Gif | crate::wallpaper::Kind::Video)),
                slider!("motion.speed", "Speed", 0.0, 2.0, 0.01, Times, motion.speed),
                slider!("motion.push", "Music makes it faster", 0.0, 2.0, 0.01, Percent, motion.push),
                switch!("motion.play_in_silence", "Goes on without music", motion.play_in_silence, moving),
                slider!("motion.rate", "Speed of the video", 0.25, 2.0, 0.05, Times, motion.rate, moving),
            ],
        },
    ]
}

/// The settings of the program.
pub fn settings() -> Vec<Section<Config>> {
    vec![
        Section {
            title: "Music",
            switch: None,
            controls: vec![
                switch!("listen", "Listen to what the speakers play", listen),
                pick!("hear", "Listen to", Hear, hear, |c| c.listen),
                slider!("sensitivity", "Sensitivity", 0.2, 3.0, 0.01, Percent, sensitivity, |c| c.listen),
                slider!("smoothing", "Smoothness", 0.0, 1.0, 0.01, Percent, smoothing, |c| c.listen),
            ],
        },
        Section {
            title: "Power",
            switch: None,
            controls: vec![
                slider!("fps", "Most frames in a second", 15.0, 144.0, 1.0, Frames, fps),
                pick!("pause", "Rest", Pause, pause),
                switch!("rest_on_battery", "Rest on battery", rest_on_battery),
            ],
        },
        Section {
            title: "Change by itself",
            switch: Some((|c| c.shuffle, |c, v| c.shuffle = v)),
            controls: vec![slider!("shuffle_minutes", "Every", 1.0, 240.0, 1.0, Minutes, shuffle_minutes), switch!("shuffle_favourites", "Only favourites", shuffle_favourites)],
        },
        Section {
            title: "Program",
            switch: None,
            controls: vec![
                Control { key: "accent", label: "Accent", when: |_| true, kind: Kind::Accent },
                pick!("theme", "Theme", Theme, theme),
                pick!("language", "Language", Language, language),
                switch!("one_for_all", "The same wallpaper on every screen", one_for_all),
            ],
        },
    ]
}

/// The list of settings for the documentation, as Markdown.
pub fn reference() -> String {
    fn table<T>(out: &mut String, sections: Vec<Section<T>>, fresh: &T) {
        for s in sections {
            out.push_str(&format!("\n### {}\n\n| Key | What it does | Values | Default |\n|---|---|---|---|\n", s.title));
            for c in s.controls {
                let (values, usual) = match c.kind {
                    Kind::Slider { min, max, get, .. } => (format!("{min} to {max}"), format!("{}", get(fresh))),
                    Kind::Pick { options, get, .. } => (options.join(", "), options[get(fresh)].to_string()),
                    Kind::Switch { get, .. } => ("`true`, `false`".into(), get(fresh).to_string()),
                    Kind::Text { get, .. } => ("text".into(), format!("`{}`", get(fresh))),
                    Kind::Inks => (format!("2 to {MOST_INKS} colours, `\"#rrggbb\"`"), "three violets".into()),
                    Kind::Ink { get, .. } => ("`\"#rrggbb\"`".into(), format!("`{}`", get(fresh).0.hex())),
                    Kind::Accent => ("`\"#rrggbb\"`, `\"windows\"`, or nothing for violet".into(), "violet".into()),
                };
                out.push_str(&format!("| `{}` | {} | {values} | {usual} |\n", c.key, c.label));
            }
        }
    }
    let mut out =
        String::from("# Settings\n\nMade by `dithpaper --reference`; change `crates/core/src/controls.rs`, not this file.\n\n## A wallpaper\n\n`%LOCALAPPDATA%\\Dithpaper\\wallpapers\\<name>.toml`\n");
    table(&mut out, editor(), &Wallpaper::default());
    out.push_str("\n## The program\n\n`%LOCALAPPDATA%\\Dithpaper\\config.toml`\n");
    table(&mut out, settings(), &Config::default());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The key in the list is the place in the file.
    fn check<T: serde::Serialize>(sections: Vec<Section<T>>, fresh: &T) {
        let v = toml::Value::try_from(fresh).unwrap();
        for c in sections.into_iter().flat_map(|s| s.controls) {
            let at = c.key.split('.').try_fold(&v, |v, k| v.get(k));
            assert!(at.is_some(), "{} is not in the file", c.key);
            if let Kind::Slider { min, max, get, .. } = c.kind {
                assert!((min..=max).contains(&get(fresh)), "{}: the default is out of range", c.key);
                assert!((at.unwrap().as_float().unwrap() as f32 - get(fresh)).abs() < 1e-5, "{} is another field", c.key);
            }
        }
    }
    #[test]
    fn every_setting_stands_in_its_file() {
        check(editor(), &Wallpaper::default());
        check(settings(), &Config::default());
    }
    #[test]
    fn the_documentation_is_up_to_date() {
        let there = include_str!("../../../docs/SETTINGS.md").replace("\r\n", "\n");
        assert!(there == reference(), "run: dithpaper --reference > docs/SETTINGS.md");
    }
    #[test]
    fn numbers_are_shown_as_people_write_them() {
        assert_eq!([Unit::Signed.show(-0.004), Unit::Signed.show(0.5), Unit::Percent.show(0.25), Unit::Signed.show(0.0)], ["0", "+50", "25 %", "0"]);
    }
}

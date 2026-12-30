//! What a wallpaper is: where its picture comes from, how it is turned into dots, and what music does to it.
//! Each one is a small file that can be read, changed by hand and given to somebody else.
use serde::{Deserialize, Serialize};
use smooth_shapes::color::{rgb, Color};

/// Something chosen from a short list.
pub trait Choice: Copy + PartialEq + 'static {
    const ALL: &'static [Self];
    /// In the order of `ALL`, in English.
    const LABELS: &'static [&'static str];
    fn index(self) -> usize {
        Self::ALL.iter().position(|c| *c == self).unwrap_or(0)
    }
    fn at(i: usize) -> Self {
        Self::ALL[i.min(Self::ALL.len() - 1)]
    }
}

#[macro_export]
macro_rules! choice {
    ($(#[$m:meta])* $name:ident { $first:ident = $fl:literal $(, $v:ident = $l:literal)* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { #[default] $first $(, $v)* }
        impl $crate::wallpaper::Choice for $name {
            const ALL: &'static [Self] = &[$name::$first $(, $name::$v)*];
            const LABELS: &'static [&'static str] = &[$fl $(, $l)*];
        }
    };
}

choice!(
    /// What one dot looks like.
    Shape { Square = "Square", Round = "Round", Diamond = "Diamond", Cross = "Cross", Letters = "Letters" }
);
choice!(
    /// How it is decided which cells get a dot. The order is the one the shader knows.
    Pattern {
        Bayer4 = "Bayer 4×4",
        Bayer2 = "Bayer 2×2",
        Bayer8 = "Bayer 8×8",
        BlueNoise = "Blue noise",
        Clustered = "Newspaper",
        Lines = "Lines",
        Noise = "Grain",
        Size = "Dot size",
    }
);
choice!(
    Paint { Palette = "Palette", Original = "Original colours" }
);
choice!(
    Fit { Cover = "Fill", Contain = "Whole picture" }
);
choice!(
    /// Where a wave sets out.
    From { Centre = "A point", Left = "Left", Right = "Right", Bottom = "Below", Top = "Above" }
);
choice!(
    Edge { Bottom = "Below", Top = "Above", Left = "Left", Right = "Right", Both = "Above and below", Ring = "Around a point" }
);
choice!(
    /// The outline of a wave. The order is the one the shader knows, here and in `Style`.
    Front { Round = "Round", Peaks = "Peaks", Petals = "Petals", Corners = "Corners", Torn = "Torn" }
);
choice!(
    /// How the equaliser is drawn.
    Style { Bars = "Bars", Peaks = "Peaks", Hills = "Hills", Line = "Line", Blocks = "Blocks" }
);
choice!(
    /// What happens while nothing plays.
    Idle { Still = "Stands still", Drift = "Drifts slowly" }
);

/// The scenes that are drawn by the graphics card and need no file. The number is the one the shader knows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scene {
    #[default]
    Haze = 1,
    Planet = 2,
    BlackHole = 3,
    Dunes = 4,
    Sunset = 5,
    Nebula = 6,
    Tunnel = 7,
    Aurora = 8,
    City = 9,
    Ocean = 10,
    Bloom = 11,
    Eclipse = 12,
    Smoke = 13,
    Peaks = 14,
    // From here on they bring their own colours.
    Mist = 15,
    Orbs = 16,
    Spectrum = 17,
    Tubes = 18,
    Ribbons = 19,
    Ember = 20,
    Capsules = 21,
    Oil = 22,
    Moons = 23,
    Echo = 24,
    Hoop = 25,
    Lamp = 26,
    Well = 27,
    Relief = 28,
    Prisms = 29,
    Aura = 30,
}
impl Scene {
    /// Whether it brings its own colours, and is not only light and dark.
    pub fn coloured(self) -> bool {
        self as i32 >= Scene::Mist as i32
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Scene(Scene),
    /// A picture, an animated GIF or a video. A name without a folder lies in the media folder of the program.
    File(String),
}
impl Default for Source {
    fn default() -> Self {
        Source::Scene(Scene::Haze)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Scene,
    Picture,
    Gif,
    Video,
}
pub const PICTURES: &[&str] = &["jpg", "jpeg", "png", "webp", "bmp", "tif", "tiff", "jxl", "avif", "heic"];
pub const VIDEOS: &[&str] = &["mp4", "webm", "mov", "mkv", "avi", "wmv", "m4v"];

/// What a file is, by its name; `None` for what cannot be shown.
pub fn kind_of(path: &str) -> Option<Kind> {
    let e = path.rsplit_once('.')?.1.to_lowercase();
    match e.as_str() {
        "gif" => Some(Kind::Gif),
        e if PICTURES.contains(&e) => Some(Kind::Picture),
        e if VIDEOS.contains(&e) => Some(Kind::Video),
        _ => None,
    }
}
impl Source {
    pub fn kind(&self) -> Kind {
        match self {
            Source::Scene(_) => Kind::Scene,
            Source::File(f) => kind_of(f).unwrap_or(Kind::Picture),
        }
    }
}

/// A colour that is written as `#rrggbb`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink(pub Color);
impl Serialize for Ink {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0.hex())
    }
}
impl<'de> Deserialize<'de> for Ink {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let t = String::deserialize(d)?;
        Color::parse(&t).map(Ink).ok_or_else(|| serde::de::Error::custom(format!("not a colour: {t}")))
    }
}
pub fn inks(hex: &[u32]) -> Vec<Ink> {
    hex.iter().map(|h| Ink(rgb(*h))).collect()
}
/// The shader has room for so many.
pub const MOST_INKS: usize = 8;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// The side of a cell in pixels of the screen.
    pub cell: f32,
    /// How much of a cell stays empty between two dots.
    pub gap: f32,
    pub shape: Shape,
    /// From empty to full, for `Shape::Letters`.
    pub letters: String,
    pub pattern: Pattern,
    /// 0: hard steps between colours, 1: as many dots as the light asks for.
    pub spread: f32,
    pub paint: Paint,
    /// Steps of each colour, for `Paint::Original`.
    pub levels: f32,
    /// From dark to light.
    pub palette: Vec<Ink>,
    pub brightness: f32,
    pub contrast: f32,
    pub gamma: f32,
    pub saturation: f32,
    pub invert: bool,
    pub soften: f32,
    pub glow: f32,
    pub vignette: f32,
    pub fit: Fit,
    pub zoom: f32,
    pub x: f32,
    pub y: f32,
}
impl Default for Look {
    fn default() -> Self {
        Look {
            cell: 4.0,
            gap: 0.0,
            shape: Shape::Square,
            letters: " .:-=+*#%@".into(),
            pattern: Pattern::Bayer4,
            spread: 1.0,
            paint: Paint::Palette,
            levels: 4.0,
            palette: inks(&[0x0a0214, 0x5a1fa0, 0xa566e0]),
            brightness: 0.0,
            contrast: 1.0,
            gamma: 1.0,
            saturation: 1.0,
            invert: false,
            soften: 0.0,
            glow: 0.0,
            vignette: 0.0,
            fit: Fit::Cover,
            zoom: 1.0,
            x: 0.0,
            y: 0.0,
        }
    }
}

/// The sound travels over the picture: where it passes, dots move together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Waves {
    pub on: bool,
    pub amount: f32,
    /// How soft a wave is.
    pub width: f32,
    /// Heights of the screen in a second.
    pub speed: f32,
    /// How much of it arrives at the far end.
    pub reach: f32,
    pub from: From,
    pub x: f32,
    pub y: f32,
    /// How much a wave pushes the picture aside.
    pub bend: f32,
    /// How much of `colour` it leaves on the dots it passes.
    pub tint: f32,
    pub colour: Ink,
    pub form: Front,
    /// How many peaks, petals or corners, and how far they stick out.
    pub points: f32,
    pub depth: f32,
    /// Part of a whole turn, and turns in four seconds while music plays.
    pub turn: f32,
    pub spin: f32,
    pub twist: f32,
    /// From a broad swell to a thin line.
    pub line: f32,
    /// One beat sends out so many, that far apart.
    pub rings: f32,
    pub gap: f32,
}
impl Default for Waves {
    fn default() -> Self {
        Waves {
            on: true,
            amount: 0.6,
            width: 0.3,
            speed: 0.9,
            reach: 0.6,
            from: From::Centre,
            x: 0.0,
            y: 0.0,
            bend: 0.0,
            tint: 0.0,
            colour: Ink(rgb(0x4fd8ff)),
            form: Front::Round,
            points: 8.0,
            depth: 0.5,
            turn: 0.0,
            spin: 0.0,
            twist: 0.0,
            line: 0.0,
            rings: 1.0,
            gap: 0.08,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pulse {
    pub on: bool,
    /// Bass lights up what is light already.
    pub bass: f32,
    /// Treble lets single dots go.
    pub sparkle: f32,
    /// Bass brings the picture closer.
    pub zoom: f32,
}
impl Default for Pulse {
    fn default() -> Self {
        Pulse { on: true, bass: 0.35, sparkle: 0.25, zoom: 0.0 }
    }
}

/// The picture itself bends, as if it lay under water.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Water {
    pub on: bool,
    pub amount: f32,
    pub scale: f32,
    pub speed: f32,
}
impl Default for Water {
    fn default() -> Self {
        Water { on: false, amount: 0.35, scale: 0.4, speed: 0.5 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bars {
    pub on: bool,
    pub edge: Edge,
    pub style: Style,
    pub count: f32,
    pub height: f32,
    pub gap: f32,
    pub strength: f32,
    /// Bass in the middle, the same on both sides.
    pub mirror: bool,
    /// For `Edge::Ring`.
    pub radius: f32,
    pub x: f32,
    pub y: f32,
    pub spin: f32,
    /// In `colour`, and not in the lightest of the palette.
    pub own: bool,
    pub colour: Ink,
}
impl Default for Bars {
    fn default() -> Self {
        Bars {
            on: false,
            edge: Edge::Bottom,
            style: Style::Bars,
            count: 48.0,
            height: 0.22,
            gap: 0.3,
            strength: 0.8,
            mirror: true,
            radius: 0.2,
            x: 0.0,
            y: 0.0,
            spin: 0.0,
            own: false,
            colour: Ink(rgb(0xff7ac0)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Motion {
    pub idle: Idle,
    /// How fast scenes move, and drifting ones while nothing plays.
    pub speed: f32,
    /// How much louder music makes them faster.
    pub push: f32,
    /// Videos and GIFs go on without music.
    pub play_in_silence: bool,
    pub rate: f32,
}
impl Default for Motion {
    fn default() -> Self {
        Motion { idle: Idle::Still, speed: 0.3, push: 0.6, play_in_silence: false, rate: 1.0 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wallpaper {
    pub name: String,
    pub source: Source,
    pub look: Look,
    pub waves: Waves,
    pub pulse: Pulse,
    pub water: Water,
    pub bars: Bars,
    pub motion: Motion,
}

impl Wallpaper {
    /// Files are written by hand too: bring everything back to where the program can draw it.
    pub fn tidy(&mut self) {
        for s in crate::controls::editor() {
            for c in s.controls {
                if let crate::controls::Kind::Slider { min, max, get, set, .. } = c.kind {
                    let v = get(self);
                    set(self, if v.is_finite() { v.clamp(min, max) } else { min });
                }
            }
        }
        self.look.palette.truncate(MOST_INKS);
        while self.look.palette.len() < 2 {
            let i = self.look.palette.len();
            self.look.palette.push(Look::default().palette[i]);
        }
        if self.look.letters.chars().count() < 2 {
            self.look.letters = Look::default().letters;
        }
        self.look.letters = self.look.letters.chars().take(32).collect();
    }
    /// The same look with another picture. Scenes with colours of their own are shown in them, the others need a palette.
    pub fn made_from(&self, source: &Source) -> Wallpaper {
        let mut w = self.clone();
        if w.source != *source {
            if let Source::Scene(s) = source {
                w.look.paint = if s.coloured() { Paint::Original } else { Paint::Palette };
            }
            w.source = source.clone();
        }
        w
    }
    pub fn read(text: &str) -> Result<Wallpaper, String> {
        let mut w: Wallpaper = toml::from_str(text).map_err(|e| e.to_string())?;
        w.tidy();
        Ok(w)
    }
    pub fn write(&self) -> String {
        toml::to_string_pretty(self).unwrap_or_default()
    }
    /// Whether it moves without any sound.
    pub fn restless(&self) -> bool {
        match self.source.kind() {
            Kind::Scene => self.motion.idle == Idle::Drift && self.motion.speed > 0.0,
            Kind::Picture => self.motion.idle == Idle::Drift && self.water.on && self.water.speed > 0.0,
            Kind::Gif | Kind::Video => self.motion.play_in_silence,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_wallpaper_survives_its_file() {
        let mut w = Wallpaper { name: "Noche".into(), source: Source::File("edward.png".into()), ..Default::default() };
        w.look.shape = Shape::Letters;
        w.bars.on = true;
        assert_eq!(Wallpaper::read(&w.write()).unwrap(), w);
        w.source = Source::Scene(Scene::BlackHole);
        assert_eq!(Wallpaper::read(&w.write()).unwrap(), w);
    }
    #[test]
    fn a_file_may_say_little_or_nonsense() {
        assert_eq!(Wallpaper::read("").unwrap(), Wallpaper::default());
        let w = Wallpaper::read("[look]\ncell = 900\ngamma = nan\npalette = [\"#ffffff\"]\nletters = \"\"\n[waves]\nspeed = -3").unwrap();
        assert!(w.look.cell <= 64.0 && w.look.gamma > 0.0 && w.waves.speed > 0.0);
        assert_eq!((w.look.palette.len(), w.look.letters.as_str()), (2, " .:-=+*#%@"));
        let many = format!("[look]\npalette = [{}]", vec!["\"#123456\""; 30].join(","));
        assert_eq!(Wallpaper::read(&many).unwrap().look.palette.len(), MOST_INKS);
        assert!(Wallpaper::read("[look]\npalette = [\"red\"]").is_err());
    }
    #[test]
    fn another_picture_keeps_the_look() {
        let mut w = Wallpaper::default();
        w.look.cell = 7.0;
        let c = w.made_from(&Source::Scene(Scene::Mist));
        assert_eq!((c.look.paint, c.look.cell), (Paint::Original, 7.0));
        assert_eq!(c.made_from(&Source::Scene(Scene::Dunes)).look.paint, Paint::Palette);
        // What somebody has chosen for this one stays.
        let mut own = c.clone();
        own.look.paint = Paint::Palette;
        assert_eq!(own.made_from(&Source::Scene(Scene::Mist)), own);
        assert_eq!(c.made_from(&Source::File("a.png".into())).look.paint, Paint::Original);
    }
    #[test]
    fn files_are_told_apart_by_name() {
        assert_eq!([kind_of("a.PNG"), kind_of("a.b.gif"), kind_of("x.webm"), kind_of("x.exe"), kind_of("png")], [Some(Kind::Picture), Some(Kind::Gif), Some(Kind::Video), None, None]);
    }
}

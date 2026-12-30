//! The settings of the program, kept in `config.toml`.
use crate::choice;
use crate::controls::{settings, Kind};
use serde::{Deserialize, Serialize};
use smooth_shapes::color::Color;
use std::collections::BTreeMap;

choice!(
    /// When a screen stops moving because nobody sees it.
    Pause { Covered = "Behind a window that fills the screen", Fullscreen = "Only in full screen, as in games", Never = "Never" }
);
choice!(
    /// Whose sound counts.
    Hear { Players = "Music and videos", Everything = "Everything that sounds" }
);
choice!(
    Language { System = "As in Windows", En = "English", Es = "Español" }
);
choice!(
    Theme { System = "As in Windows", Dark = "Dark", Light = "Light" }
);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub listen: bool,
    pub hear: Hear,
    pub sensitivity: f32,
    pub smoothing: f32,
    pub fps: f32,
    pub pause: Pause,
    pub rest_on_battery: bool,
    pub shuffle: bool,
    pub shuffle_minutes: f32,
    pub shuffle_favourites: bool,
    pub language: Language,
    pub theme: Theme,
    /// `#rrggbb`, `windows`, or empty for the violet of the program.
    pub accent: String,
    pub one_for_all: bool,
    /// The wallpaper of every screen that has none of its own.
    pub wallpaper: String,
    pub favourites: Vec<String>,
    /// Programs by the names of their files: those that never count, and those that always do.
    pub never: Vec<String>,
    pub always: Vec<String>,
    /// By the path of the device, because the numbers of Windows change with a restart.
    pub screens: BTreeMap<String, String>,
}
impl Default for Config {
    fn default() -> Self {
        Config {
            listen: true,
            hear: Hear::Players,
            sensitivity: 1.0,
            smoothing: 0.4,
            fps: 60.0,
            pause: Pause::Covered,
            rest_on_battery: false,
            shuffle: false,
            shuffle_minutes: 30.0,
            shuffle_favourites: false,
            language: Language::System,
            theme: Theme::System,
            accent: String::new(),
            one_for_all: true,
            wallpaper: crate::gallery::FIRST.into(),
            favourites: vec![],
            never: vec![],
            always: vec![],
            screens: BTreeMap::new(),
        }
    }
}

impl Config {
    pub fn read(text: &str) -> Result<Config, String> {
        let mut c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        for k in settings().into_iter().flat_map(|s| s.controls) {
            if let Kind::Slider { min, max, get, set, .. } = k.kind {
                let v = get(&c);
                set(&mut c, if v.is_finite() { v.clamp(min, max) } else { min });
            }
        }
        if c.accent != "windows" && Color::parse(&c.accent).is_none() {
            c.accent.clear();
        }
        Ok(c)
    }
    pub fn write(&self) -> String {
        toml::to_string_pretty(self).unwrap_or_default()
    }
    /// Which wallpaper a screen shows.
    pub fn on(&self, screen: &str) -> &str {
        match self.screens.get(screen) {
            Some(w) if !self.one_for_all => w,
            _ => &self.wallpaper,
        }
    }
    /// Show it there, or everywhere when all screens are to look alike or none is named.
    pub fn put(&mut self, screen: Option<&str>, id: &str) {
        match screen {
            Some(s) if !self.one_for_all => {
                self.screens.insert(s.into(), id.into());
            }
            _ => {
                self.wallpaper = id.into();
                self.screens.clear();
            }
        }
    }
    /// It is gone from the library.
    pub fn forget(&mut self, id: &str) {
        self.favourites.retain(|f| f != id);
        self.screens.retain(|_, w| w != id);
        if self.wallpaper == id {
            self.wallpaper = crate::gallery::FIRST.into();
        }
    }
    pub fn favour(&mut self, id: &str) {
        match self.favourites.iter().position(|f| f == id) {
            Some(i) => {
                self.favourites.remove(i);
            }
            None => self.favourites.push(id.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_accent_is_a_colour_or_none() {
        for (there, read) in [("red", ""), ("windows", "windows"), ("#7aa2f7", "#7aa2f7"), ("", "")] {
            assert_eq!(Config::read(&format!("accent = \"{there}\"")).unwrap().accent, read);
        }
    }
    #[test]
    fn settings_survive_their_file() {
        let mut c = Config { one_for_all: false, theme: Theme::Light, ..Default::default() };
        c.put(Some(r"\\?\DISPLAY#GSM#1"), "eclipse");
        c.favour("eclipse");
        assert_eq!(Config::read(&c.write()).unwrap(), c);
        assert_eq!(Config::read("fps = 9999\nunknown = 1").unwrap().fps, 144.0);
    }
    #[test]
    fn every_screen_has_a_wallpaper() {
        let mut c = Config::default();
        c.put(Some("left"), "a");
        assert_eq!((c.on("left"), c.on("right")), ("a", "a"), "one for all");
        c.one_for_all = false;
        c.put(Some("left"), "b");
        assert_eq!((c.on("left"), c.on("right")), ("b", "a"));
        c.forget("b");
        assert_eq!(c.on("left"), "a");
        c.put(Some("left"), "b");
        c.put(None, "c");
        assert_eq!((c.on("left"), c.on("right")), ("c", "c"));
        c.forget("c");
        assert_eq!(c.on("left"), crate::gallery::FIRST);
    }
}

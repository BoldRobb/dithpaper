//! The wallpapers there are: those that come with the program and the files of the user.
use crate::gallery;
use crate::store::write_atomic;
use crate::wallpaper::{Source, Wallpaper};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub w: Wallpaper,
    /// It is a file of the user, and not one that comes with the program.
    pub own: bool,
}

pub struct Library {
    dir: PathBuf,
    pub all: Vec<Entry>,
    /// Files that could not be read, and why.
    pub bad: Vec<(String, String)>,
}

impl Library {
    pub fn open(dir: &Path) -> Library {
        let mut l = Library { dir: dir.into(), all: vec![], bad: vec![] };
        l.reload();
        l
    }
    fn wallpapers(&self) -> PathBuf {
        self.dir.join("wallpapers")
    }
    pub fn media(&self) -> PathBuf {
        self.dir.join("media")
    }
    /// Own ones first, by name; then those that come with the program, in their order.
    pub fn reload(&mut self) {
        self.bad.clear();
        let mut own = vec![];
        for f in std::fs::read_dir(self.wallpapers()).into_iter().flatten().flatten().map(|f| f.path()) {
            let Some(id) = f.file_stem().map(|s| s.to_string_lossy().into_owned()).filter(|_| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("toml"))) else { continue };
            match std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| Wallpaper::read(&t)) {
                Ok(mut w) => {
                    if w.name.is_empty() {
                        w.name = id.clone();
                    }
                    own.push(Entry { id, w, own: true });
                }
                Err(e) => self.bad.push((id, e)),
            }
        }
        own.sort_by_key(|e| e.w.name.to_lowercase());
        // An own one with the same name takes the place of the one that comes with the program.
        let built = gallery::all().into_iter().filter(|(id, _)| !own.iter().any(|e| e.id == *id)).map(|(id, w)| Entry { id: id.into(), w, own: false });
        self.all = own.iter().cloned().chain(built).collect();
    }
    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.all.iter().find(|e| e.id == id)
    }
    /// The one that is asked for, or the first that comes with the program.
    pub fn or_first(&self, id: &str) -> &Entry {
        self.get(id).or_else(|| self.get(gallery::FIRST)).unwrap_or(&self.all[0])
    }
    /// Where the picture of a wallpaper lies.
    pub fn path(&self, w: &Wallpaper) -> Option<PathBuf> {
        let Source::File(f) = &w.source else { return None };
        let p = Path::new(f);
        Some(if p.is_absolute() { p.into() } else { self.media().join(p) })
    }
    /// A file name that nobody uses yet.
    fn free(&self, name: &str) -> String {
        let base = slug(name);
        (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") }).find(|id| self.get(id).is_none()).unwrap_or(base)
    }
    /// Keep a wallpaper. Those that come with the program are never changed: a copy is made and its name returned.
    pub fn save(&mut self, id: &str, w: &Wallpaper) -> std::io::Result<String> {
        let mut w = w.clone();
        let id = match self.get(id) {
            Some(e) if e.own => id.to_string(),
            _ => {
                let id = self.free(&w.name);
                // The number that keeps the files apart tells the two in the gallery apart, too.
                if let Some(n) = id.strip_prefix(&format!("{}-", slug(&w.name))) {
                    w.name = format!("{} {n}", w.name);
                }
                id
            }
        };
        write_atomic(&self.wallpapers().join(format!("{id}.toml")), w.write().as_bytes())?;
        self.reload();
        Ok(id)
    }
    /// A new wallpaper of a picture or a video, which is copied so that it can be moved or deleted where it was.
    pub fn import(&mut self, file: &Path) -> std::io::Result<String> {
        let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let w = Wallpaper { name, source: Source::File(self.bring(file)?), ..Default::default() };
        self.save("", &w)
    }
    /// Copy a file to the ones the wallpapers are made from. Returns the name it has there.
    pub fn bring(&self, file: &Path) -> std::io::Result<String> {
        let base = slug(&file.file_stem().unwrap_or_default().to_string_lossy());
        let ext = file.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        std::fs::create_dir_all(self.media())?;
        let name = (1..).map(|n| if n == 1 { format!("{base}.{ext}") } else { format!("{base}-{n}.{ext}") }).find(|n| !self.media().join(n).exists()).unwrap_or_default();
        std::fs::copy(file, self.media().join(&name))?;
        Ok(name)
    }
    /// A wallpaper somebody else has made.
    pub fn adopt(&mut self, text: &str, name: &str) -> Result<String, String> {
        let mut w = Wallpaper::read(text)?;
        if w.name.is_empty() {
            w.name = name.into();
        }
        self.save("", &w).map_err(|e| e.to_string())
    }
    /// Its picture goes too, unless another wallpaper shows it.
    pub fn delete(&mut self, id: &str) -> std::io::Result<()> {
        let Some(e) = self.get(id).filter(|e| e.own).cloned() else { return Ok(()) };
        std::fs::remove_file(self.wallpapers().join(format!("{id}.toml")))?;
        self.reload();
        if let Some(p) = self.path(&e.w).filter(|p| p.starts_with(self.media())) {
            if !self.all.iter().any(|o| o.w.source == e.w.source) {
                let _ = std::fs::remove_file(p);
            }
        }
        Ok(())
    }
}

/// A name for a file that every system takes.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        let c = match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            c if c.is_ascii_alphanumeric() => c,
            _ => '-',
        };
        if c != '-' || !out.ends_with('-') {
            out.push(c);
        }
    }
    let out: String = out.trim_matches('-').chars().take(48).collect();
    // Windows keeps some names for itself.
    let taken = ["con", "prn", "aux", "nul"].contains(&out.as_str()) || out.len() == 4 && (out.starts_with("com") || out.starts_with("lpt"));
    if out.is_empty() || taken {
        format!("wallpaper-{out}").trim_matches('-').into()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Tmp(PathBuf);
    impl Tmp {
        fn new(n: &str) -> Tmp {
            let p = std::env::temp_dir().join(format!("dithpaper-{n}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Tmp(p)
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn names_become_file_names() {
        assert_eq!([slug("Señor Año!!"), slug("  ../..\\x"), slug("con"), slug("日本"), slug("")], ["senor-ano", "x", "wallpaper-con", "wallpaper", "wallpaper"]);
    }
    #[test]
    fn changing_one_of_ours_makes_a_copy() {
        let t = Tmp::new("copy");
        let mut l = Library::open(&t.0);
        let before = l.all.len();
        let mut w = l.or_first("no such thing").w.clone();
        w.look.cell = 9.0;
        let id = l.save(gallery::FIRST, &w).unwrap();
        assert_ne!(id, gallery::FIRST);
        assert_eq!(l.all.len(), before + 1);
        assert_ne!(l.get(gallery::FIRST).unwrap().w.look.cell, 9.0);
        w.look.cell = 5.0;
        assert_eq!(l.save(&id, &w).unwrap(), id, "an own one is changed in its place");
        assert_eq!((l.all.len(), l.get(&id).unwrap().w.look.cell), (before + 1, 5.0));
    }
    #[test]
    fn a_picture_comes_and_goes_with_its_wallpaper() {
        let t = Tmp::new("media");
        let from = t.0.join("Mi Foto.PNG");
        std::fs::write(&from, b"x").unwrap();
        let mut l = Library::open(&t.0.join("home"));
        let (a, b) = (l.import(&from).unwrap(), l.import(&from).unwrap());
        assert_eq!((a.as_str(), b.as_str()), ("mi-foto", "mi-foto-2"));
        let shown = l.path(&l.get(&a).unwrap().w).unwrap();
        assert!(shown.is_file());
        let w = l.get(&a).unwrap().w.clone();
        let c = l.save("", &w).unwrap();
        l.delete(&a).unwrap();
        assert!(shown.is_file(), "the copy still shows it");
        l.delete(&c).unwrap();
        assert!(!shown.exists() && from.is_file());
        l.delete(gallery::FIRST).unwrap();
        assert!(l.get(gallery::FIRST).is_some());
    }
    #[test]
    fn a_broken_file_does_not_take_the_others_along() {
        let t = Tmp::new("bad");
        std::fs::create_dir_all(t.0.join("wallpapers")).unwrap();
        std::fs::write(t.0.join("wallpapers/bad.toml"), "[look\n").unwrap();
        std::fs::write(t.0.join("wallpapers/good.toml"), "").unwrap();
        let l = Library::open(&t.0);
        assert_eq!((l.bad.len(), l.get("good").unwrap().w.name.as_str()), (1, "good"));
    }
}

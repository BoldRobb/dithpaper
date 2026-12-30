//! The texts of the interface. English is the key; another language is a file with one line for each text.
use crate::config::Language;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::LazyLock;

const ES: &str = include_str!("lang/es.txt");
static SPANISH: AtomicBool = AtomicBool::new(false);

fn parse(text: &'static str) -> HashMap<&'static str, &'static str> {
    text.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once(" = ")).collect()
}
static TEXTS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| parse(ES));

/// `system` is what Windows calls its language, such as `es-MX`.
pub fn choose(l: Language, system: &str) {
    SPANISH.store(l == Language::Es || l == Language::System && system.to_lowercase().starts_with("es"), Relaxed);
}
pub fn tr(en: &'static str) -> &'static str {
    if SPANISH.load(Relaxed) {
        TEXTS.get(en).copied().unwrap_or(en)
    } else {
        en
    }
}

/// The name of a wallpaper that comes with the program.
pub fn named(en: &str) -> String {
    if SPANISH.load(Relaxed) { TEXTS.get(en).copied().unwrap_or(en) } else { en }.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::{editor, settings, Kind, Section};
    fn texts<T>(all: Vec<Section<T>>) -> Vec<String> {
        all.into_iter()
            .flat_map(|s| {
                let mut v = vec![s.title];
                for c in s.controls {
                    v.push(c.label);
                    if let Kind::Pick { options, .. } = c.kind {
                        v.extend(options);
                    }
                }
                v
            })
            .map(String::from)
            .collect()
    }
    /// What stands in `tr("…")` in the sources of the program.
    fn used(dir: &std::path::Path, out: &mut Vec<String>) {
        for f in std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path()) {
            if f.is_dir() {
                used(&f, out);
            } else if f.extension().is_some_and(|e| e == "rs") {
                let t = std::fs::read_to_string(&f).unwrap();
                out.extend(t.split("tr(\"").skip(1).filter_map(|r| r.split_once('"')).map(|r| r.0.to_string()));
            }
        }
    }
    #[test]
    fn everything_is_translated() {
        let mut all = texts(editor());
        all.extend(texts(settings()));
        all.extend(crate::gallery::all().into_iter().map(|w| w.1.name));
        all.extend(crate::gallery::SCENES.iter().map(|s| s.1.to_string()));
        used(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/src"), &mut all);
        let there = &*TEXTS;
        // The names of languages stay as they are.
        let missing: Vec<_> = all.iter().filter(|t| !there.contains_key(t.as_str()) && !["English", "Español"].contains(&t.as_str())).collect();
        assert!(missing.is_empty(), "not in es.txt: {missing:#?}");
        let idle: Vec<_> = there.keys().filter(|k| !all.iter().any(|a| a == *k)).collect();
        assert!(idle.is_empty(), "in es.txt, but nobody says it: {idle:#?}");
    }
}

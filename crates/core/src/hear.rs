//! Which programs move the wallpaper.
use crate::config::{Config, Hear};

/// A program that has something to do with sound.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Program {
    /// The name of its file in small letters, such as `spotify.exe`. Settings go by it.
    pub exe: String,
    pub name: String,
    /// Windows knows it as something that plays music or videos: the ones with buttons to pause and skip.
    pub player: bool,
    /// Something of it is open towards the speakers.
    pub playing: bool,
}

/// Whether it is listened to: what was said about this program counts first, then whether only players are wanted.
pub fn counts(c: &Config, p: &Program) -> bool {
    let named = |l: &[String]| l.iter().any(|e| e.eq_ignore_ascii_case(&p.exe));
    !named(&c.never) && (named(&c.always) || c.hear == Hear::Everything || p.player)
}
/// The other way round for this program, and nothing written down that would be so anyway.
pub fn flip(c: &mut Config, p: &Program) {
    let to = !counts(c, p);
    c.never.retain(|e| !e.eq_ignore_ascii_case(&p.exe));
    c.always.retain(|e| !e.eq_ignore_ascii_case(&p.exe));
    if counts(c, p) != to {
        if to { &mut c.always } else { &mut c.never }.push(p.exe.clone());
    }
}

/// Whether a player, by the name it has given Windows, is this program. `None` when that name says nothing about any program.
pub fn same(app: &str, exe: &str) -> bool {
    let app = app.to_lowercase();
    // Firefox and its relatives go by a number.
    if app == "308046b0af4a39cb" {
        return exe == "firefox.exe";
    }
    let stem = exe.trim_end_matches(".exe");
    if app.contains("zunemusic") || app.contains("zunevideo") {
        return stem == "microsoft.media.player" || stem == "video.ui" || stem == "music.ui";
    }
    stem.len() > 2 && app.contains(stem)
}

/// Some players, such as relatives of Firefox, give Windows a number for a name. Only then may one guess who it is: a name that
/// can be read and fits nobody belongs to a player that is silent, and not to whoever else makes a sound.
pub fn nameless(app: &str) -> bool {
    app.len() >= 12 && app.bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(exe: &str, player: bool) -> Program {
        Program { exe: exe.into(), player, ..Default::default() }
    }
    #[test]
    fn a_game_does_not_dance_but_music_does() {
        let mut c = Config::default();
        assert!(counts(&c, &p("spotify.exe", true)) && !counts(&c, &p("valorant.exe", false)));
        c.hear = Hear::Everything;
        assert!(counts(&c, &p("valorant.exe", false)));
        c.never.push("Valorant.exe".into());
        assert!(!counts(&c, &p("valorant.exe", false)));
    }
    #[test]
    fn a_switch_goes_there_and_back() {
        for hear in [Hear::Players, Hear::Everything] {
            for player in [true, false] {
                let mut c = Config { hear, ..Default::default() };
                let p = p("brave.exe", player);
                let was = counts(&c, &p);
                flip(&mut c, &p);
                assert_eq!(counts(&c, &p), !was);
                flip(&mut c, &p);
                assert_eq!((counts(&c, &p), c.never.len() + c.always.len()), (was, 0), "nothing is left behind");
            }
        }
    }
    #[test]
    fn players_are_found_by_their_name() {
        assert!(same("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "spotify.exe"));
        assert!(same("Brave", "brave.exe") && same("308046B0AF4A39CB", "firefox.exe"));
        assert!(same("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic", "microsoft.media.player.exe"));
        assert!(nameless("6F193CCC56814779") && !nameless("Brave") && !nameless("Chrome._crx_cinhimbnkk"));
        assert!(!same("Brave", "chrome.exe") && !same("", "x.exe") && !same("308046B0AF4A39CB", "brave.exe"));
    }
}

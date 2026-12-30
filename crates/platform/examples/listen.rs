//! Prints which programs have sound, which of them count, and how loud it gets.
//! `cargo run -p dithpaper-platform --example listen -- players|everything [never:spotify.exe] [always:game.exe]`
use dithpaper_core::config::{Config, Hear};
use dithpaper_core::hear::counts;
use dithpaper_platform::ear::{Sound, WINDOW};
use std::time::Duration;

fn main() {
    let mut c = Config::default();
    for a in std::env::args().skip(1) {
        match a.split_once(':') {
            Some(("never", e)) => c.never.push(e.into()),
            Some(("always", e)) => c.always.push(e.into()),
            _ => c.hear = if a == "everything" { Hear::Everything } else { Hear::Players },
        }
    }
    let s = Sound::start(&c, || {});
    s.want(WINDOW, true);
    let mut loud = 0f32;
    for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(50));
        loud = s.heard().bars.iter().copied().fold(loud, f32::max);
    }
    for p in s.programs() {
        println!("{} {:24} {:32} player: {:5} playing: {}", if counts(&c, &p) { "✓" } else { " " }, p.exe, p.name, p.player, p.playing);
    }
    println!("loudest bar: {loud:.2}");
}

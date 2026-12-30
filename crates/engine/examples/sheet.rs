//! Draw the wallpapers that come with the program into one picture each, to look at them while working on the shader.
//! `cargo run -p dithpaper-engine --example sheet --profile fast -- out 960 540 [steps of music] [id…]`
use dithpaper_core::{
    gallery,
    sound::{Heard, Pretend, Tuning},
    wallpaper::Wallpaper,
};
use dithpaper_engine::{media, Canvas, Gpu};
use std::path::Path;
use std::time::{Duration, Instant};

fn main() -> windows::core::Result<()> {
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED).ok()? };
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (dir, w, h, steps) = (Path::new(&a[0]), a[1].parse().unwrap(), a[2].parse().unwrap(), a.get(3).map_or(0, |s| s.parse().unwrap()));
    std::fs::create_dir_all(dir)?;
    let gpu = Gpu::new()?;
    let mut all: Vec<(String, Wallpaper)> = gallery::all().into_iter().map(|(i, w)| (i.to_string(), w)).collect();
    if a.len() > 4 {
        all.retain(|(i, _)| a[4..].contains(i));
        all.extend(a[4..].iter().filter(|f| f.ends_with(".toml")).map(|f| ("file".to_string(), Wallpaper::read(&std::fs::read_to_string(f).unwrap()).unwrap())));
    }
    for (id, wp) in all {
        let mut p = Pretend::default();
        let mut heard = Heard::default();
        for _ in 0..steps {
            heard = p.step(Tuning::default()).clone();
        }
        let (t, v) = gpu.target(w, h)?;
        let path = if let dithpaper_core::wallpaper::Source::File(f) = &wp.source { Some(Path::new(f)) } else { None };
        let mut m = media::Media::open(&gpu, media::load(path, 2560)?)?;
        let mut c = Canvas::at(6.0);
        let mut now = Instant::now();
        for _ in 0..if path.is_some() { 40 } else { 1 } {
            m.step(&gpu, now, true, 1.0);
            gpu.draw(&mut c, &v, (w, h), &wp, &m, &heard, 1.0, now)?;
            now += Duration::from_millis(16);
            if path.is_some() {
                std::thread::sleep(Duration::from_millis(16));
            }
        }
        media::save_png(&dir.join(format!("{id}.png")), &media::Pixels { w, h, bgra: gpu.read(&t)? })?;
        println!("{id}");
    }
    Ok(())
}

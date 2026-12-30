//! Films wallpapers to a made-up beat, one PNG for each frame. `tools/banner.py` puts them together for the README.
//! `cargo run -p dithpaper-engine --example film --profile fast -- out 426 240 80 id…`
use dithpaper_core::gallery;
use dithpaper_core::sound::{Pretend, Tuning};
use dithpaper_engine::media::{save_png, Media, Pixels};
use dithpaper_engine::{Canvas, Gpu};
use std::path::Path;
use std::time::{Duration, Instant};

fn main() -> windows::core::Result<()> {
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED).ok()? };
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (dir, w, h, n) = (Path::new(&a[0]), a[1].parse().unwrap(), a[2].parse().unwrap(), a[3].parse::<u32>().unwrap());
    let gpu = Gpu::new()?;
    for (id, wp) in gallery::all().into_iter().filter(|(i, _)| a[4..].iter().any(|x| x == i)) {
        std::fs::create_dir_all(dir.join(id))?;
        let (t, v) = gpu.target(w, h)?;
        let (mut beat, mut c, mut now) = (Pretend::default(), Canvas::at(6.0), Instant::now());
        (0..240).for_each(|_| {
            beat.step(Tuning::default());
        });
        for f in 0..n {
            // Three steps of sound for each frame: 20 frames in a second.
            (0..3).for_each(|_| {
                beat.step(Tuning::default());
            });
            gpu.draw(&mut c, &v, (w, h), &wp, &Media::None, beat.heard(), 2.0 / wp.look.cell, now)?;
            now += Duration::from_millis(50);
            save_png(&dir.join(id).join(format!("{f:03}.png")), &Pixels { w, h, bgra: gpu.read(&t)? })?;
        }
    }
    Ok(())
}

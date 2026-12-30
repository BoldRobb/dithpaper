//! Films one wallpaper to a real piece of music, for `tools/promo`. Raw BGRA frames go to the standard output.
//! `cargo run -p dithpaper-engine --example clip --profile fast -- <id|toml> <mono f32 48 kHz> <first second> <seconds> <w> <h> <fps> <cell>`
use dithpaper_core::sound::{Ear, Tuning, RATE};
use dithpaper_core::{gallery, wallpaper::Wallpaper};
use dithpaper_engine::media::Media;
use dithpaper_engine::{Canvas, Gpu};
use std::io::Write;
use std::time::{Duration, Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED).ok()? };
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a[i].parse::<f32>().unwrap();
    let (from, long, w, h, fps, cell) = (n(2), n(3), n(4) as u32, n(5) as u32, n(6), n(7));
    let mut wp = match gallery::all().into_iter().find(|(id, _)| *id == a[0]) {
        Some((_, w)) => w,
        None => Wallpaper::read(&std::fs::read_to_string(&a[0])?)?,
    };
    wp.look.cell = cell;
    let song: Vec<f32> = std::fs::read(&a[1])?.as_chunks().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
    let gpu = Gpu::new()?;
    let (t, v) = gpu.target(w, h)?;
    let (mut ear, mut c, mut now) = (Ear::new(48_000.0), Canvas::at(6.0), Instant::now());
    let mut out = std::io::stdout().lock();
    let each = (48_000.0 / RATE) as usize;
    let mut steps = 0;
    for f in 0..(long * fps).round() as u32 {
        // It has listened from the start, so waves that set out before are on their way.
        while steps as f32 / RATE <= from + f as f32 / fps {
            (0..each).for_each(|i| {
                if let Some(s) = song.get(steps * each + i) {
                    ear.push(*s);
                }
            });
            ear.step(Tuning::default());
            steps += 1;
        }
        gpu.draw(&mut c, &v, (w, h), &wp, &Media::None, ear.heard(), 1.0, now)?;
        now += Duration::from_secs_f32(1.0 / fps);
        out.write_all(&gpu.read(&t)?)?;
    }
    Ok(())
}

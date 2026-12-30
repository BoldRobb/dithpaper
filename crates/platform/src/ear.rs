//! Listens to what the speakers play. Nothing is recorded: what is kept of it are the numbers in `Heard`, for four seconds.
use crate::util::{take, thread};
use dithpaper_core::sound::{Ear, Heard, Tuning, RATE};
use std::sync::atomic::{AtomicU8, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

/// Who wants to hear something.
pub const WALL: u8 = 1;
pub const WINDOW: u8 = 2;

pub struct Sound {
    heard: Mutex<Heard>,
    tuning: Mutex<Tuning>,
    wanted: AtomicU8,
    woken: (Mutex<()>, Condvar),
    /// Called when it is no longer silent.
    begin: Box<dyn Fn() + Send + Sync>,
}

impl Sound {
    pub fn start(begin: impl Fn() + Send + Sync + 'static) -> Arc<Sound> {
        let s = Arc::new(Sound { heard: Default::default(), tuning: Default::default(), wanted: AtomicU8::new(0), woken: Default::default(), begin: Box::new(begin) });
        let me = s.clone();
        thread("ear", move || loop {
            {
                let mut g = me.woken.0.lock().unwrap();
                while me.wanted.load(SeqCst) == 0 {
                    g = me.woken.1.wait(g).unwrap();
                }
            }
            // The output may change or vanish; start over with whatever is there.
            let _ = me.listen();
            *me.heard.lock().unwrap() = Heard::default();
            if me.wanted.load(SeqCst) != 0 {
                std::thread::sleep(Duration::from_millis(500));
            }
        });
        s
    }
    pub fn want(&self, who: u8, yes: bool) {
        let was = if yes { self.wanted.fetch_or(who, SeqCst) } else { self.wanted.fetch_and(!who, SeqCst) };
        if yes && was == 0 {
            let _g = self.woken.0.lock().unwrap();
            self.woken.1.notify_all();
        }
    }
    pub fn tune(&self, t: Tuning) {
        *self.tuning.lock().unwrap() = t;
    }
    pub fn heard(&self) -> Heard {
        self.heard.lock().unwrap().clone()
    }

    fn listen(&self) -> Result<()> {
        unsafe {
            let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let usual = || -> Result<(IMMDevice, String)> {
                let d = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
                let id = take(d.GetId()?);
                Ok((d, id))
            };
            let (d, here) = usual()?;
            let c: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
            let f = c.GetMixFormat()?;
            let (channels, rate, bits) = ((*f).nChannels as usize, (*f).nSamplesPerSec as f32, (*f).wBitsPerSample);
            let r = c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, f, None);
            CoTaskMemFree(Some(f as _));
            r?;
            // The shared mix is always 32-bit float.
            if bits != 32 || channels == 0 {
                return Ok(());
            }
            let cap: IAudioCaptureClient = c.GetService()?;
            c.Start()?;
            let mut ear = Ear::new(rate);
            let step = Duration::from_secs_f32(1.0 / RATE);
            let (mut due, mut quiet, mut looked) = (Instant::now(), true, Instant::now());
            while self.wanted.load(SeqCst) != 0 {
                // Nothing to hear: it is enough to look now and then.
                due = if quiet { Instant::now() + Duration::from_millis(40) } else { (due + step).max(Instant::now()) };
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
                let mut any = false;
                while cap.GetNextPacketSize()? > 0 {
                    let (mut p, mut n, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                    cap.GetBuffer(&mut p, &mut n, &mut flags, None, None)?;
                    if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 == 0 && !p.is_null() {
                        let all = std::slice::from_raw_parts(p as *const f32, n as usize * channels);
                        if all.iter().any(|s| s.abs() > 1e-5) {
                            any = true;
                            all.chunks_exact(channels).for_each(|f| ear.push(together(f)));
                        }
                    }
                    cap.ReleaseBuffer(n)?;
                }
                if any || !quiet {
                    let tuning = *self.tuning.lock().unwrap();
                    let h = ear.step(tuning);
                    let now_quiet = h.silent();
                    self.heard.lock().unwrap().clone_from(h);
                    if quiet && !now_quiet {
                        due = Instant::now();
                        (self.begin)();
                    }
                    quiet = now_quiet;
                }
                // Headphones were plugged in, or another output was chosen.
                if looked.elapsed() > Duration::from_secs(2) {
                    looked = Instant::now();
                    if usual()?.1 != here {
                        break;
                    }
                }
            }
            c.Stop()
        }
    }
}

/// All channels as one. Headphones that pretend to have eight get music on two of them, and the silent ones do not count.
fn together(frame: &[f32]) -> f32 {
    let (sum, loud) = frame.iter().filter(|s| **s != 0.0).fold((0.0, 0), |(sum, n), s| (sum + s, n + 1));
    sum / loud.max(frame.len().min(2)) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn music_is_as_loud_on_eight_channels_as_on_two() {
        assert_eq!(together(&[0.5, 0.3, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]), together(&[0.5, 0.3]));
        assert_eq!((together(&[0.5, 0.0]), together(&[0.4]), together(&[0.0; 6])), (0.25, 0.4, 0.0));
    }
}

//! Listens to what the speakers play. Nothing is recorded: what is kept of it are the numbers in `Heard`, for four seconds.
//!
//! Each program that counts is listened to on its own, as Windows can hand over what one of them plays. Where it cannot, or where
//! everything counts, it is the sum of the output in use.
use crate::programs::{usual_output, Look, Source};
use crate::util::thread;
use dithpaper_core::config::{Config, Hear};
use dithpaper_core::hear::{counts, Program};
use dithpaper_core::sound::{Ear, Heard, Tuning, RATE};
use std::collections::VecDeque;
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::SeqCst};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::{E_ABORT, E_FAIL};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VT_BLOB;

/// Who wants to hear something.
pub const WALL: u8 = 1;
pub const WINDOW: u8 = 2;
/// Samples in a second. The clients are asked for this, whatever the device has.
const HZ: u32 = 48_000;

pub struct Sound {
    heard: Mutex<Heard>,
    settings: Mutex<Config>,
    /// The settings about programs have changed.
    anew: AtomicBool,
    programs: Mutex<Vec<Program>>,
    wanted: AtomicU8,
    woken: (Mutex<()>, Condvar),
    /// Called when it is no longer silent.
    begin: Box<dyn Fn() + Send + Sync>,
}

/// One stream that is listened to.
struct Tap {
    /// The process; 0 for the whole output.
    pid: u32,
    client: IAudioClient,
    capture: IAudioCaptureClient,
    channels: usize,
    samples: VecDeque<f32>,
}

impl Sound {
    pub fn start(cfg: &Config, begin: impl Fn() + Send + Sync + 'static) -> Arc<Sound> {
        let s = Arc::new(Sound {
            heard: Default::default(),
            settings: Mutex::new(cfg.clone()),
            anew: AtomicBool::new(false),
            programs: Default::default(),
            wanted: AtomicU8::new(0),
            woken: Default::default(),
            begin: Box::new(begin),
        });
        let me = s.clone();
        thread("ear", move || {
            let mut look = Look::default();
            loop {
                {
                    let mut g = me.woken.0.lock().unwrap();
                    while me.wanted.load(SeqCst) == 0 {
                        g = me.woken.1.wait(g).unwrap();
                    }
                }
                me.listen(&mut look);
                *me.heard.lock().unwrap() = Heard::default();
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
    pub fn settings(&self, c: &Config) {
        *self.settings.lock().unwrap() = c.clone();
        self.anew.store(true, SeqCst);
    }
    pub fn heard(&self) -> Heard {
        self.heard.lock().unwrap().clone()
    }
    /// The programs with sound, as of the last second.
    pub fn programs(&self) -> Vec<Program> {
        self.programs.lock().unwrap().clone()
    }

    /// Until nobody wants to hear any more.
    fn listen(&self, look: &mut Look) {
        const AGAIN: Duration = Duration::from_millis(700);
        let mut ear = Ear::new(HZ as f32);
        let step = Duration::from_secs_f32(1.0 / RATE);
        let (mut taps, mut output): (Vec<Tap>, String) = (vec![], String::new());
        let (mut due, mut quiet, mut looked) = (Instant::now(), true, None::<Instant>);
        // Those that could not be listened to are left alone for a while.
        let mut refused: Vec<(u32, Instant)> = vec![];
        while self.wanted.load(SeqCst) != 0 {
            if self.anew.swap(false, SeqCst) || looked.is_none_or(|l| l.elapsed() >= AGAIN) {
                looked = Some(Instant::now());
                let cfg = self.settings.lock().unwrap().clone();
                let sources = look.sources();
                *self.programs.lock().unwrap() = sources.iter().map(|s| s.program.clone()).collect();
                refused.retain(|r| r.1.elapsed() < Duration::from_secs(30));
                self.choose(&cfg, &sources, &mut taps, &mut output, &mut refused);
            }
            // Nothing to hear: it is enough to look now and then.
            let pause = if taps.is_empty() && quiet { Duration::from_millis(200) } else { Duration::from_millis(40) };
            due = if quiet { Instant::now() + pause } else { (due + step).max(Instant::now()) };
            std::thread::sleep(due.saturating_duration_since(Instant::now()));
            taps.retain_mut(|t| t.drain().is_ok());
            // All of them together, as they come out of the speakers.
            let n = taps.iter().map(|t| t.samples.len()).max().unwrap_or(0);
            let mut any = false;
            for _ in 0..n {
                let s: f32 = taps.iter_mut().filter_map(|t| t.samples.pop_front()).sum();
                any |= s.abs() > 1e-5;
                ear.push(s);
            }
            if any || !quiet {
                let c = self.settings.lock().unwrap();
                let tuning = Tuning { sensitivity: c.sensitivity, smoothing: c.smoothing };
                drop(c);
                let h = ear.step(tuning);
                let now_quiet = h.silent();
                self.heard.lock().unwrap().clone_from(h);
                if quiet && !now_quiet {
                    due = Instant::now();
                    (self.begin)();
                }
                quiet = now_quiet;
            }
        }
    }

    /// Open what is to be listened to from now on, and close the rest.
    fn choose(&self, cfg: &Config, sources: &[Source], taps: &mut Vec<Tap>, output: &mut String, refused: &mut Vec<(u32, Instant)>) {
        // One stream is enough where nobody is left out.
        let all = cfg.hear == Hear::Everything && sources.iter().all(|s| counts(cfg, &s.program));
        if all {
            let Ok((d, id)) = usual_output() else { return taps.clear() };
            if *output != id || !taps.iter().any(|t| t.pid == 0) {
                taps.clear();
                output.clone_from(&id);
                taps.extend(Tap::output(&d).ok());
            }
            return;
        }
        output.clear();
        let wanted: Vec<u32> = sources.iter().filter(|s| s.program.playing && counts(cfg, &s.program)).flat_map(|s| s.pids.iter().copied()).collect();
        taps.retain(|t| wanted.contains(&t.pid));
        for pid in wanted {
            if taps.iter().any(|t| t.pid == pid) || refused.iter().any(|r| r.0 == pid) {
                continue;
            }
            match Tap::process(pid) {
                Ok(t) => taps.push(t),
                Err(_) => refused.push((pid, Instant::now())),
            }
        }
    }
}

impl Tap {
    fn open(pid: u32, client: IAudioClient, how: u32) -> Result<Tap> {
        const CHANNELS: u16 = 2;
        // 3 is WAVE_FORMAT_IEEE_FLOAT.
        let f = WAVEFORMATEX { wFormatTag: 3, nChannels: CHANNELS, nSamplesPerSec: HZ, nAvgBytesPerSec: HZ * CHANNELS as u32 * 4, nBlockAlign: CHANNELS * 4, wBitsPerSample: 32, cbSize: 0 };
        unsafe {
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | how, 2_000_000, 0, &f, None)?;
            let capture = client.GetService()?;
            client.Start()?;
            Ok(Tap { pid, client, capture, channels: CHANNELS as usize, samples: VecDeque::new() })
        }
    }
    fn output(d: &IMMDevice) -> Result<Tap> {
        // Windows brings what the device has into our shape.
        Tap::open(0, unsafe { d.Activate(CLSCTX_ALL, None)? }, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY)
    }
    /// Only what this process and those it has started play.
    fn process(pid: u32) -> Result<Tap> {
        let mut p = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: pid, ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE },
            },
        };
        // It only points to what lies here, so it must not free it.
        let v = ManuallyDrop::new(PROPVARIANT {
            Anonymous: PROPVARIANT_0 {
                Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                    vt: VT_BLOB,
                    Anonymous: PROPVARIANT_0_0_0 { blob: BLOB { cbSize: size_of_val(&p) as u32, pBlobData: &mut p as *mut _ as _ } },
                    ..Default::default()
                }),
            },
        });
        let (send, done) = channel();
        let handler: IActivateAudioInterfaceCompletionHandler = Done(Mutex::new(send)).into();
        unsafe {
            let asked = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*v), &handler)?;
            done.recv_timeout(Duration::from_secs(2)).map_err(|_| Error::from(E_ABORT))?;
            let (mut r, mut made) = (E_FAIL, None);
            asked.GetActivateResult(&mut r, &mut made)?;
            r.ok()?;
            Tap::open(pid, made.ok_or(E_FAIL)?.cast()?, 0)
        }
    }
    fn drain(&mut self) -> Result<()> {
        unsafe {
            while self.capture.GetNextPacketSize()? > 0 {
                let (mut p, mut n, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                self.capture.GetBuffer(&mut p, &mut n, &mut flags, None, None)?;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null() {
                    self.samples.extend(std::iter::repeat_n(0.0, n as usize));
                } else {
                    self.samples.extend(std::slice::from_raw_parts(p as *const f32, n as usize * self.channels).chunks_exact(self.channels).map(together));
                }
                self.capture.ReleaseBuffer(n)?;
            }
        }
        Ok(())
    }
}
impl Drop for Tap {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Done(Mutex<Sender<()>>);
impl IActivateAudioInterfaceCompletionHandler_Impl for Done_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.lock().unwrap().send(());
        Ok(())
    }
}

/// All channels as one. A side that is silent still counts, so that one of two stays half as loud.
fn together(frame: &[f32]) -> f32 {
    frame.iter().sum::<f32>() / frame.len() as f32
}

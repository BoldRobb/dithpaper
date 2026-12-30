//! From samples to movement: loudness by pitch, and what was heard in the last seconds.
//! The spectrum follows the one Smooth uses for the wave in its pill.

/// Samples looked at together. At 48 kHz that is 43 ms.
const N: usize = 2048;
pub const BARS: usize = 64;
/// How much is remembered, in steps. The waves on the picture are read from here.
pub const PAST: usize = 256;
/// Steps in a second.
pub const RATE: f32 = 60.0;
const LOW: f32 = 40.0;
const HIGH: f32 = 14_000.0;
const SILENCE: f32 = -120.0;
/// How far below its loudest moments a band can drop before it counts as nothing, in dB.
const SPAN: f32 = 26.0;
/// Anything whose peaks are lower than this is shown as quiet, not blown up.
const FAINT: f32 = -46.0;

/// What there is to draw at one moment. Everything is 0 to 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    /// Bass, middle, treble, all together.
    pub now: [f32; 4],
    pub bars: [f32; BARS],
    /// The same four, newest first, `RATE` a second.
    pub past: Vec<[f32; 4]>,
}
impl Default for Heard {
    fn default() -> Self {
        Heard { now: [0.0; 4], bars: [0.0; BARS], past: vec![[0.0; 4]; PAST] }
    }
}
impl Heard {
    /// Nothing is left of the last sound, also not far out on the picture.
    pub fn silent(&self) -> bool {
        self.now == [0.0; 4] && self.bars.iter().all(|b| *b == 0.0) && self.past.iter().all(|p| *p == [0.0; 4])
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    pub sensitivity: f32,
    /// 0: every hit is sharp, 1: all of it flows.
    pub smoothing: f32,
}
impl Default for Tuning {
    fn default() -> Self {
        Tuning { sensitivity: 1.0, smoothing: 0.4 }
    }
}

pub struct Ear {
    rate: f32,
    ring: Vec<f32>,
    at: usize,
    /// Something came in since the last step.
    fresh: bool,
    /// The loudest each band has been lately.
    top: [f32; BARS],
    slow: [f32; 3],
    heard: Heard,
}

impl Ear {
    pub fn new(rate: f32) -> Ear {
        Ear { rate, ring: vec![0.0; N], at: 0, fresh: false, top: [FAINT; BARS], slow: [0.0; 3], heard: Heard::default() }
    }
    pub fn push(&mut self, s: f32) {
        self.ring[self.at] = s;
        self.at = (self.at + 1) % N;
        self.fresh = true;
    }
    pub fn heard(&self) -> &Heard {
        &self.heard
    }
    /// Called `RATE` times a second, also while nothing comes in.
    pub fn step(&mut self, t: Tuning) -> &Heard {
        let db = if std::mem::take(&mut self.fresh) { bands(&self.ring, self.at, self.rate) } else { [SILENCE; BARS] };
        let mut raw = [0.0; BARS];
        for (t, db) in self.top.iter_mut().zip(db) {
            // It takes some ten seconds to get used to a quieter song.
            *t = (*t - 0.05).max(db).max(FAINT);
        }
        let loudest = self.top.iter().copied().fold(FAINT, f32::max);
        for ((r, db), top) in raw.iter_mut().zip(db).zip(self.top) {
            // Mostly against its own peaks, and a little against the loudest band.
            let top = top * 0.7 + loudest * 0.3;
            *r = (((db - top) / SPAN + 1.0).clamp(0.0, 1.0) * t.sensitivity).min(1.0);
        }
        let calm = t.smoothing.clamp(0.0, 1.0);
        let (up, down) = (0.85 - 0.6 * calm, 0.30 - 0.22 * calm);
        let follow = |was: f32, now: f32| {
            let v = was + (now - was) * if now > was { up } else { down };
            if v < 0.004 {
                0.0
            } else {
                v
            }
        };
        for (b, r) in self.heard.bars.iter_mut().zip(raw) {
            *b = follow(*b, r);
        }
        let mean = |from: f32, to: f32| {
            let (a, b) = (bar_of(from), bar_of(to).max(bar_of(from) + 1));
            raw[a..b].iter().sum::<f32>() / (b - a) as f32
        };
        let three = [mean(LOW, 160.0), mean(160.0, 2000.0), mean(2000.0, HIGH)];
        let mut now = [0.0; 4];
        for i in 0..3 {
            // Music as it is sold today is loud all the time. What moves the picture is what stands out from the last second.
            self.slow[i] += (three[i] - self.slow[i]) * 0.03;
            now[i] = ((three[i] - self.slow[i]) * 2.4 + three[i] * 0.3).clamp(0.0, 1.0);
        }
        now[3] = (three[0] * 0.5 + three[1] * 0.3 + three[2] * 0.2).clamp(0.0, 1.0);
        for (h, n) in self.heard.now.iter_mut().zip(now) {
            *h = follow(*h, n);
        }
        self.heard.past.rotate_right(1);
        self.heard.past[0] = self.heard.now;
        &self.heard
    }
}

/// Which bar a pitch belongs to.
fn bar_of(hz: f32) -> usize {
    (((hz / LOW).ln() / (HIGH / LOW).ln() * BARS as f32) as usize).min(BARS - 1)
}

/// Loudness by pitch in dB, from the last `N` samples.
fn bands(ring: &[f32], at: usize, rate: f32) -> [f32; BARS] {
    let mut re: Vec<f32> = (0..N).map(|i| ring[(at + i) % N] * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos())).collect();
    let mut im = vec![0f32; N];
    fft(&mut re, &mut im);
    let line = |hz: f32| (hz * N as f32 / rate).clamp(1.0, (N / 2 - 2) as f32);
    let loud = |k: usize| re[k].hypot(im[k]);
    std::array::from_fn(|b| {
        let edge = |b: usize| line(LOW * (HIGH / LOW).powf(b as f32 / BARS as f32));
        let (lo, hi) = (edge(b), edge(b + 1));
        let peak = if hi - lo < 1.0 {
            // Deep bars are narrower than one line of the spectrum, so they lie between two of them.
            let (k, f) = (lo as usize, lo.fract());
            loud(k) * (1.0 - f) + loud(k + 1) * f
        } else {
            (lo as usize..=hi as usize).map(loud).fold(0.0, f32::max)
        } / (N as f32 / 4.0);
        // Music gets quieter towards the treble; lift it so that all bars dance.
        20.0 * (peak * (1.0 + b as f32 / BARS as f32 * 5.0)).max(1e-6).log10()
    })
}
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let (ws, wc) = (-std::f32::consts::TAU / len as f32).sin_cos();
        for s in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in s..s + len / 2 {
                let m = k + len / 2;
                let (tr, ti) = (re[m] * cr - im[m] * ci, re[m] * ci + im[m] * cr);
                (re[m], im[m]) = (re[k] - tr, im[k] - ti);
                re[k] += tr;
                im[k] += ti;
                (cr, ci) = (cr * wc - ci * ws, cr * ws + ci * wc);
            }
        }
        len <<= 1;
    }
}

/// A beat made up on the spot, to try a wallpaper while nothing plays.
pub struct Pretend {
    ear: Ear,
    n: u64,
    seed: u32,
}
impl Default for Pretend {
    fn default() -> Self {
        Pretend { ear: Ear::new(48_000.0), n: 0, seed: 7 }
    }
}
impl Pretend {
    pub fn step(&mut self, t: Tuning) -> &Heard {
        let tau = std::f32::consts::TAU;
        for _ in 0..(48_000.0 / RATE) as usize {
            let s = self.n as f32 / 48_000.0;
            self.n += 1;
            self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let hiss = (self.seed >> 16) as f32 / 32768.0 - 1.0;
            let beat = s * 2.0;
            // A kick on every beat, a snare on every other, a hat between them, and a slow line of notes.
            let kick = (-beat.fract() * 9.0).exp() * (tau * (50.0 + 60.0 * (-beat.fract() * 20.0).exp()) * s).sin();
            let snare = if beat as u64 % 2 == 1 { (-beat.fract() * 14.0).exp() * hiss * 0.35 } else { 0.0 };
            let hat = (-(beat * 2.0 + 0.5).fract() * 30.0).exp() * hiss * 0.12;
            let note = [220.0, 262.0, 330.0, 392.0, 330.0, 262.0, 494.0, 440.0][(beat * 2.0) as usize % 8];
            let line = (tau * note * s).sin() * (-(beat * 2.0).fract() * 3.0).exp() * 0.22;
            self.ear.push(kick * 0.7 + snare + hat + line);
        }
        self.ear.step(t)
    }
    pub fn heard(&self) -> &Heard {
        self.ear.heard()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tone(e: &mut Ear, hz: f32, loud: f32, from: usize) {
        for i in 0..800 {
            e.push((std::f32::consts::TAU * hz * (from + i) as f32 / 48_000.0).sin() * loud);
        }
    }
    #[test]
    fn a_tone_lights_up_its_bar() {
        for hz in [60.0, 250.0, 1000.0, 6000.0] {
            let mut e = Ear::new(48_000.0);
            for s in 0..20 {
                tone(&mut e, hz, 0.5, s * 800);
                e.step(Tuning::default());
            }
            let b = e.heard().bars;
            let top = (0..BARS).max_by(|x, y| b[*x].total_cmp(&b[*y])).unwrap();
            assert!(top.abs_diff(bar_of(hz)) <= 2, "{hz} Hz: bar {top}, not {}", bar_of(hz));
        }
    }
    #[test]
    fn silence_ends_in_exact_nothing() {
        let mut p = Pretend::default();
        for _ in 0..200 {
            p.step(Tuning::default());
        }
        assert!(!p.heard().silent());
        let mut e = p.ear;
        for _ in 0..PAST + 400 {
            e.step(Tuning { smoothing: 1.0, ..Default::default() });
        }
        assert!(e.heard().silent(), "or the program would never rest");
    }
    #[test]
    fn a_beat_stands_out_and_travels() {
        let mut p = Pretend::default();
        let bass: Vec<f32> = (0..600).map(|_| p.step(Tuning::default()).now[0]).skip(300).collect();
        let (most, least) = (bass.iter().copied().fold(0.0, f32::max), bass.iter().copied().fold(1.0, f32::min));
        assert!(most > 0.5 && least < 0.2, "{least}..{most}");
        let now = p.heard().now;
        p.step(Tuning::default());
        assert_eq!(p.heard().past[1], now);
    }
    #[test]
    fn quiet_music_moves_it_too() {
        let swing = |loud: f32| {
            let mut e = Ear::new(48_000.0);
            let mut v = vec![];
            for s in 0..900 {
                tone(&mut e, 80.0, if s % 30 < 8 { loud } else { loud * 0.1 }, s * 800);
                v.push(e.step(Tuning::default()).now[0]);
            }
            v[600..].iter().copied().fold(0.0, f32::max)
        };
        assert!((swing(0.5) - swing(0.05)).abs() < 0.1);
    }
}

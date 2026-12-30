"""Makes the music of the videos, 36 seconds at 120 beats a minute. It is made here, so it belongs to nobody else.
py tools/promo/song.py <out.wav>   (next to it goes the same as raw mono, for `examples/clip.rs`)"""
import sys

import numpy as np
from scipy.signal import butter, fftconvolve, lfilter, sosfilt
from scipy.io import wavfile

SR, BPM, BARS = 48000, 120, 18
BEAT = 60 / BPM
N = int(SR * BEAT * 4 * BARS)
rng = np.random.default_rng(4)
hz = lambda m: 440 * 2 ** ((m - 69) / 12)
env = lambda n, a, d: np.minimum(np.arange(n) / (a * SR + 1), 1) * np.exp(-np.arange(n) / SR / d)
band = lambda x, lo, hi: sosfilt(butter(2, [lo, hi], "band", fs=SR, output="sos"), x)
low = lambda x, f: sosfilt(butter(2, f, "low", fs=SR, output="sos"), x)
high = lambda x, f: sosfilt(butter(2, f, "high", fs=SR, output="sos"), x)


def saw(f, n, detune=0.0, phase=0.0):
    # A sum of harmonics, so that nothing folds back.
    t = np.arange(n) / SR * f * (1 + detune) + phase
    return sum(np.sin(2 * np.pi * k * t) / k for k in range(1, min(24, int(9000 / f)) + 1)) * 0.6


def put(bus, at, x, pan=0.0, gain=1.0):
    i = int(at * SR)
    n = min(len(x), N - i)
    if n > 0:
        bus[0, i : i + n] += x[:n] * gain * np.cos((pan + 1) * np.pi / 4)
        bus[1, i : i + n] += x[:n] * gain * np.sin((pan + 1) * np.pi / 4)


drums, music, bass, wet = (np.zeros((2, N)) for _ in range(4))
bar = BEAT * 4
FULL = [b for b in range(BARS) if 2 <= b < 13 or 14 <= b < 17]  # a break in bar 13, the end rings out
CHORDS = [(57, 60, 64, 67, 71), (53, 57, 60, 64, 67), (60, 64, 67, 71, 74), (55, 59, 62, 66, 69)]
ROOTS = [33, 29, 36, 31]

# Kick: a sine that falls from high to deep, and a click.
n = int(0.42 * SR)
t = np.arange(n) / SR
kick = np.sin(2 * np.pi * (46 * t + 130 / 32 * (1 - np.exp(-t * 32)))) * np.exp(-t * 8.5)
kick += high(rng.normal(size=n), 3000) * np.exp(-t * 400) * 0.25
kick = np.tanh(kick * 1.7)
n = int(0.3 * SR)
t = np.arange(n) / SR
clap = band(rng.normal(size=n), 900, 5200) * (np.exp(-t * 17) + sum(np.exp(-np.abs(t - d) * 420) for d in (0, 0.011, 0.022)) * 0.7)
hat = high(rng.normal(size=int(0.09 * SR)), 8000) * np.exp(-np.arange(int(0.09 * SR)) / SR * 62)
ride = high(rng.normal(size=int(0.3 * SR)), 7000) * np.exp(-np.arange(int(0.3 * SR)) / SR * 13)

for b in FULL:
    for q in range(4):
        at = b * bar + q * BEAT
        put(drums, at, kick, 0, 0.95)
        if q % 2:
            put(drums, at, clap, 0, 0.34)
            put(wet, at, clap, 0, 0.12)
        put(drums, at + BEAT / 2, ride, 0.15, 0.17)
        for s in range(4):
            put(drums, at + s * BEAT / 4, hat, -0.25, [0.05, 0.10, 0.03, 0.12][s])
    if b in (5, 9, 12):  # a roll into the next part
        for s in range(8):
            put(drums, b * bar + 3 * BEAT + s * BEAT / 8, clap, 0.2 * (-1) ** s, 0.05 + s * 0.028)

for b in range(BARS):
    chord, root = CHORDS[b % 4], ROOTS[b % 4]
    n = int(bar * SR * 1.05)
    pad = np.zeros((2, n))
    for i, m in enumerate(chord):
        for d in (-0.005, 0.0, 0.006):
            v = saw(hz(m), n, d, rng.random())
            pan = 0.5 + d * 70
            pad += np.vstack([v * (1 - pan), v * pan]) * 0.055
    # The filter opens towards the drop and in the break.
    bright = 500 + 1500 * b if b < 2 else 5200 if b in FULL else 900 if b == 13 else 2600
    pad = np.vstack([low(p, bright) for p in pad]) * np.minimum(np.arange(n) / 2400, 1) * np.minimum((n - np.arange(n)) / 2400, 1)
    i = int(b * bar * SR)
    k = min(n, N - i)
    music[:, i : i + k] += pad[:, :k] * (1.0 if b in FULL else 1.15)
    wet[:, i : i + k] += pad[:, :k] * 0.35
    if b in FULL:
        for s in range(8):
            if s % 2 or s in (2, 6):  # off the beat, out of the way of the kick
                m = int(BEAT / 2 * SR * 0.95)
                f = hz(root + (12 if s in (3, 7) else 0))
                v = low(saw(f, m) + 0.8 * np.sin(2 * np.pi * f * np.arange(m) / SR), 420) * env(m, 0.004, 0.28)
                put(bass, b * bar + s * BEAT / 2, v, 0, 0.75)
    if b >= 1:
        # The melody: plucked chord notes in sixteenths, with an echo.
        seq = [0, 2, 4, 2, 3, 4, 1, 4, 0, 3, 4, 2, 4, 3, 2, 1] if b % 2 else [4, 2, 3, 0, 4, 3, 2, 4, 1, 3, 4, 2, 0, 4, 3, 2]
        for s, i in enumerate(seq):
            if (b * 16 + s) % 7 == 5 or (b >= 17 and s > 0):
                continue
            m = int(0.34 * SR)
            f = hz(chord[i] + 12)
            v = low(saw(f, m) + saw(f, m, 0.004, 0.3), 1800 if b not in FULL else 4200) * env(m, 0.002, 0.10)
            at = b * bar + s * BEAT / 4
            g = 0.15 if b in FULL else 0.11
            for e in range(4):
                put(music if e == 0 else wet, at + e * BEAT * 0.75, v, 0.5 * (-1) ** (s + e), g * 0.5**e)

for b, long in ((0, 2), (13, 1)):  # noise that rises into the drop
    n = int(long * bar * SR)
    x = np.linspace(0, 1, n)
    r = rng.normal(size=n)
    r = sum(band(r, f, f * 1.8) * np.clip(1 - np.abs(x * 5 - i), 0, 1) for i, f in enumerate((400, 900, 1900, 3800, 7600, 9000)))
    put(music, b * bar, r * x**2, 0, 0.16)
n = int(2.6 * SR)
crash = high(rng.normal(size=n), 3500) * np.exp(-np.arange(n) / SR * 2.0)
boom = np.sin(2 * np.pi * (38 * np.arange(n) / SR + 2 * (1 - np.exp(-np.arange(n) / SR * 14)))) * np.exp(-np.arange(n) / SR * 2.4)
for b in (2, 6, 10, 14, 17):
    put(drums, b * bar, crash, 0, 0.12)
    put(drums, b * bar, boom, 0, 0.5 if b in (2, 14, 17) else 0.25)

# Everything but the drums steps back for the kick.
duck = np.ones(N)
m = int(BEAT * SR)
dip = 1 - 0.72 * np.exp(-np.arange(m) / SR / 0.11)
for b in FULL:
    for q in range(4):
        i = int((b * bar + q * BEAT) * SR)
        duck[i : i + m] = dip
n = int(2.2 * SR)
room = np.vstack([high(rng.normal(size=n), 250) * np.exp(-np.arange(n) / SR * 2.9) for _ in range(2)]) * 0.012
wet = np.vstack([fftconvolve(w, r)[:N] for w, r in zip(wet, room)]) + wet * 0.7
mix = drums + (music + wet) * duck + bass * (0.4 + 0.6 * duck)
fade = np.minimum((N - np.arange(N)) / (1.2 * SR), 1)
mix = np.tanh(mix / np.percentile(np.abs(mix), 99.7) * 0.95) * fade * 0.89
wavfile.write(sys.argv[1], SR, (mix.T * 32767).astype(np.int16))
mix.mean(0).astype("<f4").tofile(sys.argv[1].rsplit(".", 1)[0] + ".f32")
print(N / SR, "s, loudest", np.abs(mix).max())

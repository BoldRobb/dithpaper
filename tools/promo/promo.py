"""Puts the videos of the README together: wallpapers filmed by `examples/clip.rs`, the window recorded by `record.py`, words, and
the music of `song.py`. Everything lies on a grid of dots of six pixels, so a third of the size is still sharp. Needs Pillow, numpy.
py tools/promo/promo.py <folder with song.wav and the recordings> <clip.exe> <ffmpeg.exe> <promo|tour> <en|es> [second…]
With seconds it only saves those frames as PNG."""
import functools, json, pathlib, subprocess, sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont

folder, CLIP, FF, what, lang = pathlib.Path(sys.argv[1]), sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5]
stills = [float(s) for s in sys.argv[6:]]
W, H, FPS, DOT = 1920, 1080, 60, 6
GW, GH = W // DOT, H // DOT
es = lang == "es"


def bayer(n):
    m = np.zeros((1, 1))
    for _ in range(n):
        m = np.block([[4 * m, 4 * m + 2], [4 * m + 3, 4 * m + 1]])
    return (m + 0.5) / m.size


RAMP = np.tile(bayer(3), (GH // 8 + 1, GW // 8 + 1))[:GH, :GW]
big = lambda a, n=DOT: a.repeat(n, 0).repeat(n, 1)
smooth = lambda t: (lambda t: t * t * (3 - 2 * t))(min(max(t, 0), 1))


def font(size, weight):
    f = ImageFont.truetype("C:/Windows/Fonts/SegUIVar.ttf", size)
    f.set_variation_by_axes([weight, 36])
    return f


@functools.cache
def words(text, size, weight, colour=(255, 255, 255)):
    f = font(size, weight)
    x0, y0, x1, y1 = f.getbbox(text)
    im = Image.new("L", (x1 - x0 + 8, int(size * 1.45)))
    ImageDraw.Draw(im).text((4 - x0, size * 0.1), text, 255, f)
    return np.asarray(im, np.float32) / 255, np.array(colour, np.float32)


def write(frame, text, x, y, size, weight=600, a=1.0, colour=(255, 255, 255), centre=False):
    if a <= 0:
        return
    m, c = words(text, size, weight, colour)
    x, y = int(x - (m.shape[1] / 2 if centre else 0)), int(y)
    h, w = min(m.shape[0], H - y), min(m.shape[1], W - x)
    part, k = frame[y : y + h, x : x + w], (m[:h, :w] * a)[..., None]
    part[:] = part * (1 - k) + c * k


@functools.cache
def dotted(text, size, y):
    """Words made of the same dots as everything else."""
    im = Image.new("L", (W, H))
    ImageDraw.Draw(im).text((W / 2, y), text, 255, font(size, 700), anchor="mm")
    return np.asarray(im.resize((GW, GH), Image.BOX), np.float32) / 255


def title(frame, text, size, y, k):
    on = big((dotted(text, size, y) > 0.42) & (RAMP < k))
    frame[on] = 255


def shade(frame, how, k=1.0):
    """Darker behind words, in dots."""
    y, x = np.mgrid[0:GH, 0:GW]
    if how == "below":
        g = np.clip((y / GH - 0.58) / 0.22, 0, 1)
    elif how == "above":
        g = np.clip((0.30 - y / GH) / 0.26, 0, 1)
    else:
        g = np.clip(1.25 - np.hypot((x / GW - 0.5) * 1.25, (y / GH - 0.5) * 2.0) * 1.25, 0, 0.94)
    frame[big(RAMP < g * k)] *= 0.10


# ---- wallpapers ----

(folder / "none.f32").write_bytes(b"")


class Clip:
    def __init__(self, what, start, long, music=True, w=GW, h=GH):
        song = folder / ("song.f32" if music else "none.f32")
        # Drawn with dots of one pixel and enlarged here, which is the same picture for a fraction of the work.
        self.p = subprocess.Popen([CLIP, what, song, f"{start}", f"{long}", f"{w}", f"{h}", f"{FPS}", "1"], stdout=subprocess.PIPE)
        self.w, self.h, self.last = w, h, None

    def next(self):
        b = self.p.stdout.read(self.w * self.h * 4)
        if len(b) == self.w * self.h * 4:
            self.last = np.frombuffer(b, np.uint8).reshape(self.h, self.w, 4)[..., 2::-1]
        return self.last


def shaped(form, points=6):
    """The haze, with waves of one outline."""
    f = folder / f"wave-{form}.toml"
    f.write_text(
        f'[source]\nscene = "haze"\n[look]\npalette = ["#04030a", "#150a30", "#35186b", "#6a3ab4"]\n[waves]\namount = 1.0\nreach = 0.9\nline = 0.5\n'
        f'rings = 2.0\ngap = 0.1\ntint = 0.9\nform = "{form}"\npoints = {points}.0\ndepth = 0.8\nspin = 0.3\ncolour = "{dict(round="#4fe0ff", petals="#ff7ac0", corners="#ffb23d").get(form, "#4fe0ff")}"\n'
    )
    return str(f)


# ---- the window ----


class Window:
    size = (1240, 800)

    def __init__(self, name, start=0.0):
        self.track = json.loads((folder / f"{name}.json").read_text())
        self.i = round(start * FPS)
        self.p = subprocess.Popen([FF, "-v", "error", "-ss", f"{start}", "-i", folder / f"{name}.mkv", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], stdout=subprocess.PIPE)
        self.last = None

    def next(self):
        w, h = self.size
        b = self.p.stdout.read(w * h * 3)
        if len(b) == w * h * 3:
            self.last = np.frombuffer(b, np.uint8).reshape(h, w, 3)
        self.at = self.track[min(self.i, len(self.track) - 1)]
        # When the button went down last, for the ring around the pointer.
        self.since = next((n for n in range(24) if self.i - n > 0 and self.i - n < len(self.track) and self.track[self.i - n][2] and not self.track[self.i - n - 1][2]), 99)
        self.i += 1
        return self.last


VIEW = (150, 190, 1770, 1080)  # it runs out of the picture below
ARROW = np.array([(0, 0), (0, 17), (4, 13.4), (6.6, 19.4), (9.4, 18.2), (6.8, 12.4), (12, 12)])
mask = Image.new("L", ((VIEW[2] - VIEW[0]) * 2, (VIEW[3] - VIEW[1]) * 2))
ImageDraw.Draw(mask).rounded_rectangle((0, 0, mask.width - 1, mask.height + 80), 44, fill=255)
mask = np.asarray(mask.resize((mask.width // 2, mask.height // 2), Image.LANCZOS), np.float32)[..., None] / 255


def window(frame, v, cx, cy, wide):
    """What is around a point of the window, `wide` pixels of it."""
    shot = Image.fromarray(v.next())
    vw, vh = VIEW[2] - VIEW[0], VIEW[3] - VIEW[1]
    high = wide * vh / vw
    x, y = min(max(cx - wide / 2, 0), 1240 - wide), min(max(cy - high / 2, 0), 800 - high)
    k = vw / wide
    shot = shot.resize((vw, vh), Image.BICUBIC, (x, y, x + wide, y + high))
    d = ImageDraw.Draw(shot, "RGBA")
    px, py = (v.at[0] - x) * k, (v.at[1] - y) * k
    if v.since < 24:
        r = 14 + v.since * 2.2
        d.ellipse((px - r, py - r, px + r, py + r), outline=(255, 255, 255, int(220 * (1 - v.since / 24))), width=5)
    points = [(px + a * 2.1, py + b * 2.1) for a, b in ARROW]
    d.polygon(points, fill=(255, 255, 255, 255))
    d.line(points + points[:2], fill=(20, 20, 24, 255), width=4, joint="curve")
    part = frame[VIEW[1] : VIEW[3], VIEW[0] : VIEW[2]]
    part[:] = part * (1 - mask) + np.asarray(shot, np.float32) * mask


def beat_of(name):
    """When in half a second the beat of a recording falls, by how much brighter the preview gets."""
    v, light = Window(name), []
    for _ in range(300):
        light.append(v.next()[80:430:6, 240:860:6].mean())
    v.p.kill()
    up = np.maximum(np.diff(light), 0)
    return int(up[: len(up) // 30 * 30].reshape(-1, 30).sum(0).argmax()) / FPS


def beat_of_song():
    c = Clip("shock-wave", 8, 4)
    light = [c.next().mean() for _ in range(240)]
    up = np.maximum(np.diff(light), 0)
    return int(up[:210].reshape(-1, 30).sum(0).argmax()) / FPS


def in_time(name, start, at):
    """The start next to `start` with which the beat of the recording and that of the song agree at the second `at`."""
    off = (beat_of(name) - beat_of_song() + (at % 0.5) - start) % 0.5
    return max(start + (off if off < 0.25 else off - 0.5), 0)


# ---- the two videos ----


def camera(t, keys):
    """Between places the picture goes to and stays at: (second, x, y, width)."""
    now = keys[0][1:]
    for a, b in zip(keys, keys[1:]):
        k = smooth((t - b[0]) / 0.9)
        now = tuple(n + (m - n) * k for n, m in zip(now, b[1:]))
    return now


def seen(t, a, b, soft=0.18):
    return smooth((t - a) / soft) * smooth((b - t) / soft)


NAMES = [
    ("orbs", "Orbs", "Esferas"),
    ("tubes", "Glowing tubes", "Tubos de luz"),
    ("ember", "Ember", "Brasa"),
    ("prisms", "Prisms", "Prismas"),
    ("echo", "Echo", "Eco"),
    ("event-horizon", "Event horizon", "Horizonte de sucesos"),
    ("lamp", "Lamp", "Lámpara"),
]
FORMS = [("round", "Rings", "Aros"), ("peaks", "Peaks", "Picos"), ("petals", "Petals", "Pétalos"), ("corners", "Corners", "Esquinas")]
GRID = ["colour-mist", "tubes", "corona", "orbs", "shock-wave", "aura", "ember", "ribbons", "event-horizon"]


def promo():
    say = lambda en, sp: sp if es else en
    shots = [(0, 4, "still"), (4, 8, "title")]
    shots += [(8 + i, 9 + i, ("wall", *n)) for i, n in enumerate(NAMES)]
    shots += [(15 + i, 16 + i, ("form", *f)) for i, f in enumerate(FORMS)]
    shots += [(19, 20, ("form", "corona", "Equaliser", "Ecualizador")), (20, 26, "editor"), (26, 28, "programs"), (28, 31, "grid"), (31, 36, "end")]
    made = {}

    def draw(shot, t):
        a, b, kind = shot
        u = t - a
        if shot not in made:
            long = b - a + 0.5
            made[shot] = {
                "still": lambda: Clip("shock-wave", 0, long, False),
                "title": lambda: Clip("shock-wave", a, long),
                "grid": lambda: [Clip(g, a, long, True, 213, 120) for g in GRID],
                "end": lambda: Clip("colour-mist", a, long),
                "editor": lambda: (Clip("violet-haze", a, long), Window(f"editor-{lang}", in_time(f"editor-{lang}", 1.35, a))),
                "programs": lambda: (Clip("violet-haze", a, long), Window(f"programs-{lang}", 0.55)),
            }.get(kind, lambda: Clip(kind[1] if kind[0] == "wall" or kind[1] == "corona" else shaped(kind[1], dict(peaks=9, corners=3).get(kind[1], 6)), a, long))()
        c = made[shot]
        if kind == "grid":
            sheet = np.zeros((360, 640, 3), np.uint8)
            for i, g in enumerate(c):
                y, x = i // 3 * 120, i % 3 * 213
                sheet[y + 1 : y + 119, x + 1 : x + 212] = g.next()[1:119, 1:212]
            f = big(sheet, 3).astype(np.float32)
            k = seen(u, 0.1, 3.2)
            shade(f, "middle", k)
            title(f, say("Native. 1.5 MB.", "Nativo. 1.5 MB."), 190, 480, k)
            write(f, say("No browser engine, no account, no ads.", "Sin navegador adentro, sin cuentas, sin anuncios."), W / 2, 610, 54, 500, k, centre=True)
            return f
        if kind in ("editor", "programs"):
            back, v = c
            f = big(back.next()).astype(np.float32) * 0.45
            shade(f, "above")
            if kind == "editor":
                window(f, v, *camera(u, [(0, 726, 517, 1028), (3.9, 726, 360, 1028)]))
                write(f, say("Make it yours", "Hazlo tuyo"), W / 2, 58, 84, 650, smooth(u / 0.2), centre=True)
            else:
                window(f, v, *camera(u, [(0, 612, 200, 800)]))
                write(f, say("It hears only what you choose", "Escucha solo lo que tú elijas"), W / 2, 58, 84, 650, smooth(u / 0.2), centre=True)
            return f
        f = big(c.next()).astype(np.float32)
        if kind == "still":
            for i, line in enumerate((say("Your wallpaper just sits there.", "Tu fondo solo está ahí."), say("Let it hear the music.", "Deja que escuche la música."))):
                k = seen(u, 0.25 + 1.85 * i, 1.95 + 2.05 * i, 0.3)
                if k > 0:
                    shade(f, "middle", k)
                    write(f, line, W / 2, 470, 96, 600, k, centre=True)
        elif kind == "title":
            k = seen(u, 0.0, 3.95, 0.25)
            shade(f, "middle", k)
            title(f, "Dithpaper", 330, 470, k)
            write(f, say("Wallpapers that move with your music", "Fondos que se mueven con tu música"), W / 2, 680, 66, 500, smooth((u - 0.5) / 0.3) * k, centre=True)
        elif kind == "end":
            k = smooth(u / 0.35)
            shade(f, "middle", k)
            title(f, "Dithpaper", 300, 430, k)
            k = smooth((u - 0.5) / 0.3)
            write(f, say("Free and open source, for Windows 11", "Gratis y de código abierto, para Windows 11"), W / 2, 640, 60, 500, k, centre=True)
            write(f, "github.com/BoldRobb/dithpaper", W / 2, 745, 60, 700, smooth((u - 1.0) / 0.3), centre=True)
            f *= smooth((36 - t) / 0.5)
        else:
            shade(f, "below")
            over = say("34 live wallpapers", "34 fondos vivos") if kind[0] == "wall" else say("Shape the sound", "Dale forma al sonido")
            write(f, over, 90, 850, 46, 600, 0.92)
            write(f, say(kind[2], kind[3]), 86, 905, 100, 700)
        return f

    soft = {4: 0, 20: 1, 26: 1, 28: 0, 31: 1}
    for n in range(36 * FPS):
        t = n / FPS
        now = next(s for s in shots if s[0] <= t < s[1])
        f = draw(now, t)
        before = next((s for s in shots if s[1] == now[0]), None)
        k = (t - now[0]) / 0.3
        if soft.get(now[0]) and k < 1:
            keep = big(RAMP >= k)
            f[keep] = draw(before, t)[keep]
        elif before in made and k >= 1:
            del made[before]
        yield f


def tour():
    say = lambda en, sp: sp if es else en
    # What is said, from which second of the recording.
    parts = [
        (0, 10.5, f"editor-{lang}", 0.0, [(0, 620, 340, 1240), (0.4, 726, 517, 1028), (4.7, 726, 360, 1028), (7.4, 760, 390, 960)]),
        (10.5, 14.5, f"accent-{lang}", 0.15, [(0, 592, 520, 760)]),
        (14.5, 19, f"programs-{lang}", 0.2, [(0, 592, 200, 760)]),
    ]
    lines = [
        (0, 2.55, say("Pick a shape", "Elige una forma")),
        (2.55, 4.9, say("Drag it into place", "Arrástrala a tu gusto")),
        (4.9, 7.3, say("Put any picture under it", "Ponle cualquier imagen")),
        (7.3, 10.5, say("Choose the colour", "Escoge el color")),
        (10.5, 14.5, say("Colour the app as well", "La app también cambia de color")),
        (14.5, 19, say("Decide who it listens to", "Decide a quién escucha")),
    ]
    back = Clip("violet-haze", 4, 19)
    parts[0] = (*parts[0][:3], in_time(parts[0][2], 0.25, 0), parts[0][4])
    made = {}
    for n in range(19 * FPS):
        t = n / FPS
        f = big(back.next()).astype(np.float32) * 0.45
        shade(f, "above")
        a, b, name, start, keys = part = next(p for p in parts if p[0] <= t < p[1])
        if name not in made:
            made[name] = Window(name, start)
        window(f, made[name], *camera(t - a, keys))
        for x, y, line in lines:
            write(f, line, W / 2, 58, 84, 650, seen(t, x, y, 0.15), centre=True)
        yield f * smooth((19 - t) / 0.4)


def main():
    film, start, long = (promo(), 0, 36) if what == "promo" else (tour(), 4, 19)
    out = folder / f"{what}-{lang}.mp4"
    to = None
    if not stills:
        sound = f"afade=t=in:d=0.02,afade=t=out:st={long - 1}:d=1,volume=-2dB"
        to = subprocess.Popen(
            f"{FF} -v error -y -f rawvideo -pix_fmt rgb24 -s {W}x{H} -r {FPS} -i - -ss {start} -t {long} -i {folder / 'song.wav'} -af {sound} "
            f"-c:v libx264 -preset slow -crf 17 -pix_fmt yuv420p -color_primaries bt709 -color_trc bt709 -colorspace bt709 -vf scale=out_color_matrix=bt709 -c:a aac -b:a 192k -movflags +faststart {out}".split(),
            stdin=subprocess.PIPE,
        )
    want = {round(s * FPS) for s in stills}
    for n, f in enumerate(film):
        if n in want:
            Image.fromarray(np.clip(f, 0, 255).astype(np.uint8)).save(folder / f"still-{what}-{lang}-{n / FPS:05.2f}.png")
        if want and n >= max(want):
            break
        if to:
            to.stdin.write(np.clip(f, 0, 255).astype(np.uint8).tobytes())
    if to:
        to.stdin.close()
        to.wait()
        print(out, out.stat().st_size // 1024, "KB")


main()

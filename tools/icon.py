"""Draws the icon: a sun of dots over a wave, one drawing for each size. Needs Pillow."""
from PIL import Image, ImageDraw
import io, math, struct, sys

BAYER = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]
INKS = [(18, 7, 34), (91, 35, 168), (164, 104, 230), (255, 196, 236)]


def draw(size):
    n = 16 if size <= 24 else 24 if size <= 48 else 32
    k = 8
    im = Image.new("RGBA", (n * k, n * k), INKS[0] + (255,))
    d = ImageDraw.Draw(im)
    for y in range(n):
        for x in range(n):
            u, v = (x + 0.5) / n * 2 - 1, (y + 0.5) / n * 2 - 1
            r = math.hypot(u, v + 0.12)
            light = max(0.0, 1.05 - ((u + 0.25) ** 2 + (v + 0.42) ** 2) * 0.9) if r < 0.62 else max(0.0, 0.30 - (r - 0.62) * 0.7)
            wave = 0.42 + 0.13 * math.sin(u * 4.2 + 0.6)
            if v > wave:
                light = 0.62 - (v - wave) * 1.1
            i = min(3, int(max(0.0, min(0.999, light)) * 3 + (BAYER[y % 4][x % 4] + 0.5) / 16))
            d.rectangle((x * k, y * k, x * k + k - 1, y * k + k - 1), fill=INKS[i] + (255,))
    im = im.resize((size * 4, size * 4), Image.NEAREST)
    mask = Image.new("L", im.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, size * 4 - 1, size * 4 - 1), size * 0.9, fill=255)
    im.putalpha(mask)
    return im.resize((size, size), Image.LANCZOS)


sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
parts = []
for s in sizes:
    b = io.BytesIO()
    draw(s).save(b, "PNG")
    parts.append(b.getvalue())
at = 6 + 16 * len(sizes)
with open(sys.argv[1], "wb") as f:
    f.write(struct.pack("<HHH", 0, 1, len(sizes)))
    for s, p in zip(sizes, parts):
        f.write(struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(p), at))
        at += len(p)
    f.writelines(parts)
if len(sys.argv) > 2:
    draw(256).save(sys.argv[2])

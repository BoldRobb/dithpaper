"""Makes the icon and the logo from `icon.toml`. Needs Pillow.
py tools/icon.py target/release/dithpaper.exe"""
from PIL import Image, ImageDraw
import io, pathlib, struct, subprocess, sys, tempfile

here = pathlib.Path(__file__).parent
res = here.parent / "crates/app/res"


def draw(size):
    # Fewer dots for small sizes, so that each stays a dot.
    n = 16 if size <= 24 else 24 if size <= 48 else 32
    with tempfile.TemporaryDirectory() as d:
        out = pathlib.Path(d) / "icon.png"
        subprocess.run([sys.argv[1], "--render", str(here / "icon.toml"), str(out), str(n * 8), str(n * 8)], check=True)
        im = Image.open(out).convert("RGBA").resize((size * 4, size * 4), Image.NEAREST)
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
with open(res / "dithpaper.ico", "wb") as f:
    f.write(struct.pack("<HHH", 0, 1, len(sizes)))
    for s, p in zip(sizes, parts):
        f.write(struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(p), at))
        at += len(p)
    f.writelines(parts)
(res / "logo.png").write_bytes(parts[-1])

"""Puts the frames of `examples/film.rs` side by side into one animated WebP. Needs Pillow.
py tools/banner.py <folder with the frames> <out.webp> <columns> id…"""
from PIL import Image
import pathlib, sys

frames, out, columns, ids = pathlib.Path(sys.argv[1]), sys.argv[2], int(sys.argv[3]), sys.argv[4:]
n = len(list((frames / ids[0]).glob("*.png")))
film = []
for f in range(n):
    tiles = [Image.open(frames / i / f"{f:03}.png").convert("RGB") for i in ids]
    w, h = tiles[0].size
    sheet = Image.new("RGB", (columns * w, -(-len(ids) // columns) * h))
    for i, t in enumerate(tiles):
        sheet.paste(t, (i % columns * w, i // columns * h))
    film.append(sheet)
film[0].save(out, save_all=True, append_images=film[1:], duration=50, loop=0, lossless=True, quality=70, method=6)
print(out, pathlib.Path(out).stat().st_size // 1024, "KB")

"""Records the real window while a list of moves is played to it. Nothing touches the mouse: the moves go to the window alone, and
where the pointer would be is written down for `promo.py`.

py tools/promo/record.py <out.mkv> <ffmpeg.exe> move…
  at:x,y        be there at once        go:x,y[,seconds]   get there smoothly
  click         press and let go        drag:x,y[,seconds] press, go there, let go
  wheel:n       turn the wheel          wait:seconds       film:on   start filming"""
import ctypes, json, pathlib, subprocess, sys, threading, time
from ctypes import wintypes as w

FPS = 60
u, g = ctypes.windll.user32, ctypes.windll.gdi32
ctypes.windll.shcore.SetProcessDpiAwareness(2)
ctypes.windll.winmm.timeBeginPeriod(1)
P = ctypes.c_void_p
for f in (u.FindWindowW, u.GetDC, g.CreateCompatibleDC, g.CreateDIBSection, g.SelectObject):
    f.restype = P
u.FindWindowW.argtypes = [w.LPCWSTR, w.LPCWSTR]
u.PostMessageW.argtypes = [P, w.UINT, ctypes.c_size_t, ctypes.c_ssize_t]


class Head(ctypes.Structure):
    _fields_ = [("size", w.DWORD), ("w", w.LONG), ("h", w.LONG), ("planes", w.WORD), ("bits", w.WORD), ("rest", w.DWORD * 6)]


h = P(u.FindWindowW("DithpaperWindow", None))
assert h.value, "it is not open"
r = w.RECT()
u.GetWindowRect(h, ctypes.byref(r))
W, H = r.right - r.left, r.bottom - r.top
k = u.GetDpiForWindow(h) / 96
dc, bits = P(g.CreateCompatibleDC(None)), P()
head = Head(40, W, -H, 1, 32)
bmp = P(g.CreateDIBSection(dc, ctypes.byref(head), 0, ctypes.byref(bits), None, 0))
g.SelectObject(dc, bmp)

out = pathlib.Path(sys.argv[1])
film = subprocess.Popen(
    f"{sys.argv[2]} -v error -y -f rawvideo -pix_fmt bgr0 -s {W}x{H} -r {FPS} -i - -c:v libx264 -qp 0 -preset ultrafast -pix_fmt yuv444p".split() + [str(out)],
    stdin=subprocess.PIPE,
)
x, y, down = 620.0, 400.0, False
filming, over, track = threading.Event(), threading.Event(), []


def camera():
    filming.wait()
    start, n = time.perf_counter(), 0
    while not over.is_set():
        u.PrintWindow(h, dc, 2)
        shot = ctypes.string_at(bits, W * H * 4)
        # As many frames as time has gone by, so that it runs as fast as it was.
        due = int((time.perf_counter() - start) * FPS) + 1
        for _ in range(max(due - n, 0)):
            film.stdin.write(shot)
            track.append((round(x, 1), round(y, 1), down))
        n = max(n, due)
        time.sleep(max(0, start + n / FPS - time.perf_counter()))


def tell(m, a=0):
    u.PostMessageW(h, m, a, (int(y * k) << 16) | (int(x * k) & 0xFFFF))


def glide(to, long):
    global x, y
    a, start = (x, y), time.perf_counter()
    while (t := (time.perf_counter() - start) / long) < 1:
        e = t * t * (3 - 2 * t)
        x, y = a[0] + (to[0] - a[0]) * e, a[1] + (to[1] - a[1]) * e
        tell(0x200, int(down))
        time.sleep(0.008)
    x, y = to
    tell(0x200, int(down))


def press(on):
    global down
    down = on
    tell(0x201 if on else 0x202, int(on))


t = threading.Thread(target=camera)
t.start()
for move in sys.argv[3:]:
    what, _, a = move.partition(":")
    n = [float(v) for v in a.split(",")] if a and what != "film" else []
    if what == "at":
        x, y = n
        tell(0x200)
    elif what == "go":
        glide(n[:2], n[2] if len(n) > 2 else 0.6)
    elif what == "click":
        press(True)
        time.sleep(0.09)
        press(False)
    elif what == "drag":
        press(True)
        time.sleep(0.05)
        glide(n[:2], n[2] if len(n) > 2 else 0.8)
        press(False)
    elif what == "wheel":
        # At once, before Windows notices that the mouse is somewhere else.
        tell(0x200)
        u.PostMessageW(h, 0x20A, (int(n[0] * 120) & 0xFFFF) << 16, 0)
    elif what == "wait":
        time.sleep(n[0])
    elif what == "film":
        filming.set()
filming.set()
over.set()
t.join()
film.stdin.close()
film.wait()
out.with_suffix(".json").write_text(json.dumps(track))
print(out, len(track), "frames")

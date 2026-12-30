# How Dithpaper works

What the parts are, which rules hold them together, and the reasons that cannot be read from the code.

## Rules

1. **Nothing runs when nothing happens.** In silence no frame is drawn. The sound thread looks now and then whether something plays, the window sleeps.
2. **The wallpaper of Windows is never changed**, unless somebody asks for a still picture. Ours lies on top of it, so it is there again when we are gone.
3. **What can be decided without Windows is decided in `core`** and has tests.
4. **No guest code in other programs**, no changed system files, no administrator rights.

## Crates

```
motion    springs                                   ┐ from Smooth, unchanged
shapes    colours, palettes, rectangles             ┘ MIT or Apache-2.0
paint     text, boxes, icons with Direct2D            the painter of Smooth on a surface of Direct3D; MIT or Apache-2.0
core      wallpapers, settings, sound analysis, library, texts
engine    the shader, pictures, GIFs, videos
platform  the place behind the icons, sound, monitors, tray, files
app       the window, the thread that draws the desktop, and the loop
```

## From sound to dots

```
programs → ear (loopback, 60 steps a second) → Heard: bass, middle, treble, all; 64 bars; the last 4 seconds
                                                  │
picture, GIF, video or scene ─────────────→ light │ once for each cell: read or draw, bend, let the music pass
                                                  ↓
                                              dots  once for each pixel: which cells become dots, and what they look like
```

Two passes, because cells are larger than pixels: a scene with a lot of noise in it is computed 230 000 times for 2560×1440 with cells of four pixels, not 3.7
million times. The smaller sizes of the first picture are also what the glow is made from.

**Who is heard.** `platform/programs.rs` lists the processes with a sound session and asks Windows which programs offer media controls, the same source the music pill of Smooth follows.
`core/hear.rs` decides who counts. Each of those gets a loopback stream of its own process tree, and the streams are added up. Where everything counts, one stream of the
output is enough. `cargo run -p dithpaper-platform --example listen -- players` shows what it makes of your computer.

**Waves** are not simulated. `Heard::past` keeps what was heard in the last four seconds, and a point shows what was heard as long ago as a wave needs to get there.
So the music itself runs over the picture, and nothing has to be kept for each wave. An outline only changes how far away a point is (`away` in the shader): where a peak is, the way is shorter.

**Loudness** is measured against the loudest moments of the last seconds in each band, as in Smooth. What moves the picture is mostly what *stands out* from the last
second: music as it is sold today is loud all the time, and everything would be lit all the time.

Everything ends in exact zero. That is what lets the program rest (`Heard::silent`, with a test).

**Patterns.** Bayer is computed, blue noise is made once at the start by filling the emptiest place of a 64×64 square again and again. Error diffusion (Floyd–Steinberg,
Atkinson) is missing on purpose: each cell would depend on the one before it, and one dot that moves would make all behind it flicker.

The shader is compiled by `engine/build.rs`. At run time that took two seconds.

## Behind the icons

There is no public way to draw there. Explorer makes room when it gets the message `0x052C` (`platform/desktop.rs`). Two arrangements exist:

- since build 26100 the icons are a child of `Progman`, and our windows go right below them, also as its children. They need `WS_EX_LAYERED`, and Windows only allows that
  to children if the manifest of the program names Windows 10;
- before that, a `WorkerW` appears behind the window with the icons, and ours go into it.

A child in a window of Explorer ties the message queues of both threads together. So the thread `wall` never waits without taking messages at the same time, and
everything slow happens elsewhere; otherwise the desktop would freeze with us. When Explorer ends, our windows go with it. That is noticed, and they are made again.

## When it draws

`Desk::frame` in `app/wall.rs` decides. A screen is drawn when something changed, or while it moves and can be seen. What changed is drawn once even behind other windows, so that
it is there when they go away. While something moves, or while everything is covered, it looks twice a second what lies over the screens.
Locked sessions and dark monitors rest too.

## Two graphics devices

The desktop has one and the window another, which lives as long as the window. A long list of previews cannot make the wallpaper stutter, and closing the window gives
its memory back.

## The window

Like in Smooth, a page is a function that draws itself and says in the same pass what can be clicked. There is no tree of widgets that could disagree with the picture.
Window procedures only write down what happened; the loop reads it later, so nothing is called back in the middle of a change. While Windows runs a loop of its own, as when an
edge is dragged, `app::tick` keeps us going.

## Settings

`core/controls.rs` is one list of everything that can be set. The editor and the page with the settings draw it, files are checked against it, and
[SETTINGS.md](SETTINGS.md) is made from it.

Wallpapers that come with the program are never changed. Whoever turns a knob gets a copy.

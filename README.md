<p align="center"><img src="docs/images/banner.webp" width="100%" alt="Six wallpapers made of dots, moving to a beat: mist in many colours, an ember, tubes of light, an echo, orbs and violet haze"></p>
<h1 align="center">Dithpaper</h1>
<p align="center">Wallpapers made of dots that move with your music, for Windows 11.</p>
<p align="center"><a href="../../releases/latest">Download</a> · <a href="README.es.md">Español</a> · <a href="docs/SETTINGS.md">All settings</a> · <a href="CHANGELOG.md">What is new</a></p>

https://github.com/user-attachments/assets/961449d0-fd4f-402d-a9d0-dc4b3da6dbfc

<p align="center"><sub>Turn the sound on. Also <a href="../../releases/download/v0.1.0/dithpaper-promo-en.mp4">in 1080p</a> and <a href="../../releases/download/v0.1.0/dithpaper-promo-es.mp4">in Spanish</a>.</sub></p>

Dithpaper puts a living picture behind the icons of your desktop and draws it with [dithering](https://en.wikipedia.org/wiki/Dither), the old art of making many
shades from a few colours. When something plays, it travels over the picture as waves. When nothing plays, it stands still and costs nothing.

It is one native program written in Rust. No browser engine, no background service, no account.

> **State: 0.1, very early.** It has been tried on one computer: Windows 11 build 26300, two monitors, a Radeon RX 6600. Expect rough edges, and please
> [tell us about them](../../issues/new/choose).

## What it does

**Four ways to dance**, each with its own settings and all of them at once if you like:

| | |
|---|---|
| **Waves** | the sound runs over the picture from a point or an edge, and dots gather where it passes; as rings, peaks, petals, corners or torn, thin or broad, twisted, turning, and in a colour of their own |
| **Pulse** | bass lights up what is light, treble lets single dots go |
| **Water** | the picture itself bends |
| **Equaliser** | bars, peaks, hills, a line or blocks, along an edge or around a point |

**A gallery** of 34 wallpapers, drawn live by the graphics card: half of them glow in colours of their own, the others are scenes in a palette you can change. Point at one and it dances, even without music. Every monitor can have its own.

**It hears what you want it to.** By default only players count, the ones Windows shows with buttons to pause and skip: a game or a call does not move the wallpaper. *Settings → Programs* lists everything that has
sound, with a switch for each. Or let everything count.

![The gallery](docs/images/gallery.png)

**Your own pictures, GIFs and videos.** Drop them on the window. A drawing on white paper has light and dark exchanged right away, so that it does not light up the room.

**An editor** with a live preview. Choose the picture from a shelf that shows each one the way it would look, then change size, shape and pattern of the dots, up to eight colours, or those of the picture, glow, contrast, and everything the music does. *Test beat* plays a silent
drum if you have no music at hand. What you change is saved by itself, and <kbd>Ctrl</kbd>+<kbd>Z</kbd> takes it back. Ours are never overwritten: you get a copy.

https://github.com/user-attachments/assets/fb55d2c0-e8e0-407a-a25c-00f118f3f599

- **Eight patterns:** Bayer 2×2, 4×4 and 8×8, blue noise, newspaper, lines, grain, and dots that grow
- **Five shapes:** squares, circles, diamonds, crosses, and letters of your choice, as on an old terminal
- Save a wallpaper as a picture, as the still wallpaper of Windows, or as a small file for somebody else
- Changes the wallpaper by itself every few minutes, if you want
- English and Spanish, dark and light

## Getting it

Download `dithpaper.exe` from the [latest release](../../releases/latest), or `dithpaper-arm64.exe` for a PC with an ARM processor. It is one file. Start it, and choose *Settings → Install* if
you want to keep it. The file is not signed, so Windows may warn about it the first time.

Closing the window leaves the wallpaper where it is. To stop it, right-click the icon in the notification area and choose *Quit*; the wallpaper of Windows is there again, as it was never touched.

To build it yourself, get [Rust](https://rustup.rs) and the Visual Studio C++ build tools with a Windows SDK:

```
cargo build --release
target\release\dithpaper.exe
```

| Option | |
|---|---|
| `--quiet` | start without the window |
| `--quit` | end the running copy |
| `--render <what> <png> [w h]` | draw a wallpaper once: its name, a `.toml`, or any picture |
| `--install`, `--uninstall` | copy to your programs, or remove that copy; wallpapers and settings stay |

| Keys | |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>1</kbd> … <kbd>4</kbd> | the pages |
| <kbd>Ctrl</kbd>+<kbd>O</kbd> | add pictures and videos |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd>, <kbd>Ctrl</kbd>+<kbd>Y</kbd> | undo, redo |
| <kbd>Tab</kbd>, <kbd>Enter</kbd>, <kbd>←</kbd> <kbd>→</kbd> | go through the controls, use them, move a slider |
| double click on a slider | back to where it was at the beginning |

## Sharing wallpapers

Each one is a small text file in `%LOCALAPPDATA%\Dithpaper\wallpapers`. The share button saves it, and dropping it on the window adds it. It can be written by hand, and may say as little as it likes:

```toml
name = "Quiet eclipse"

[source]
scene = "eclipse"            # or: file = "photo.jpg"

[look]
cell = 5
pattern = "blue_noise"
palette = ["#040404", "#4a3414", "#e0a030", "#fff4d0"]

[bars]
on = true
edge = "both"
```

[SETTINGS.md](docs/SETTINGS.md) lists everything. Pictures are not part of the file.

## What it costs

Release build, Ryzen 7 9700X, Radeon RX 6600, Windows 11 build 26300, monitors of 1920×1080 and 2560×1440, 60 frames a second:

| | |
|---|---|
| Program file | 1.5 MB, nothing beside it |
| Memory (private) | about 50 MB; more while the window is open |
| Both monitors dancing | 3 % of one core, about 10 % of the graphics card |
| In silence | 0.03 % of one core; no frame is drawn |

It also rests behind windows that fill the screen, in full-screen games, while the session is locked or the monitors are off, and on battery if you say so. The wallpaper is drawn once and left alone until then.

## Privacy

Dithpaper never talks to the network. To move with the music it measures what the programs you chose play: nothing is recorded, and all it keeps is how loud each pitch was in the last four seconds. It never opens a microphone.

## Known limits

- The place behind the icons has no documentation. An update of Windows may move it.
- Not tried yet: Windows 10, ARM, HDR, more than two monitors, and Explorer restarting for real.
- There is no error diffusion (Floyd–Steinberg, Atkinson). [Why](docs/DESIGN.md#from-sound-to-dots).
- The window does not speak to screen readers yet.
- Do not use it together with Wallpaper Engine or similar: both want the same place.

## The code

| | |
|---|---|
| [`crates/core`](crates/core) | wallpapers, settings, sound analysis; everything decided without asking Windows |
| [`crates/engine`](crates/engine) | the shader, pictures, GIFs, videos |
| [`crates/platform`](crates/platform) | the place behind the icons, sound, monitors, tray |
| [`crates/app`](crates/app) | the program |
| [`crates/paint`](crates/paint), [`shapes`](crates/shapes), [`motion`](crates/motion) | text and boxes, colours, springs |

[docs/DESIGN.md](docs/DESIGN.md) explains how it works and why, [CONTRIBUTING.md](CONTRIBUTING.md) how to change it. Wallpapers for the gallery are [very welcome](../../issues/new?template=wallpaper.yml).

## Thanks and licence

Dithpaper stands on [Smooth](https://github.com/fursonek/smooth), a shell for Windows 11 by its contributors. `shapes` and `motion` are theirs unchanged, `paint` is their painter on another surface,
and the way it listens to the speakers, finds monitors and installs itself follows theirs. If you like how Dithpaper feels, look at Smooth. The two are separate projects.

The program is free software under the [GNU GPL, version 3](LICENSE). `paint`, `shapes` and `motion` can be used in anything, under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE).
All wallpapers that come with it are drawn by its own shader and belong to the program.

Not affiliated with Microsoft. Windows is a trademark of Microsoft.

# Changing Dithpaper

Start with [docs/DESIGN.md](docs/DESIGN.md); it is short and says which rules must hold.

## Building

Windows 11, [Rust](https://rustup.rs) and the Visual Studio C++ build tools with a Windows SDK are all that is needed.

```
cargo build -p dithpaper-app --profile fast      builds in seconds, runs like the release
target\fast\dithpaper.exe
```

Set `DITHPAPER_HOME` to an empty folder to work without touching your own wallpapers and settings.

## Before you send a change

```
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace
```

- What can be decided without Windows belongs in `core`, with a test.
- Nothing may run while nothing happens. After a change to the loop or the sound, look at the processor time in silence.
- A change to the shader or to a page comes with a picture. `--render` and the examples of `crates/engine` make them:

  ```
  dithpaper --render eclipse out.png 1920 1080
  cargo run -p dithpaper-engine --example sheet --profile fast -- out 960 540        every wallpaper we ship
  cargo run -p dithpaper-engine --example sheet --profile fast -- out 960 540 316    the same in the middle of a song
  ```
- `unsafe` stays in `platform`, `paint`, `engine` and the window files of `app`, close to the call that needs it.
- New dependencies need a reason. There are few on purpose.

## Common changes

**A setting.** A field in `core/src/wallpaper.rs` or `config.rs`, and one entry in `core/src/controls.rs`. The window, the limits for files
written by hand and the documentation follow from that list. Then `dithpaper --reference > docs/SETTINGS.md`; a test compares the two.

**A scene.** A function in `engine/src/dots.hlsl` that returns how light a point is, a case in `scene`, a variant of `Scene` with the same number, and its name in
`SCENES` in `core/src/gallery.rs`. From 15 on they return colours instead. It has to be drawn by the shader: pictures of others do not go into this repository.

**A wallpaper for the gallery.** An entry in `all()` in the same file. You can also just [send its file](../../issues/new?template=wallpaper.yml).

**A language.** Texts go through `tr("…")`, with English as the key. `core/src/lang/es.txt` has one line for each; a test names what is missing. A third language
needs a file like it and a small change to `core/src/lang.rs`.

## Making a release

1. Write a section `## x.y.z` at the top of [CHANGELOG.md](CHANGELOG.md); it becomes the text of the release.
2. Set the same version in `Cargo.toml` and run `cargo check`, so that `Cargo.lock` follows.
3. Commit, then `git tag vx.y.z` and `git push origin main vx.y.z`. [The workflow](.github/workflows/release.yml) compares the three, tests, builds and publishes.

## Licence

Contributions to `paint`, `shapes` and `motion` are under MIT or Apache-2.0, at the choice of whoever uses them; everything else is under GPL-3.0.

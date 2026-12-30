# Settings

Made by `dithpaper --reference`; change `crates/core/src/controls.rs`, not this file.

## A wallpaper

`%LOCALAPPDATA%\Dithpaper\wallpapers\<name>.toml`

### Dots

| Key | What it does | Values | Default |
|---|---|---|---|
| `look.cell` | Size | 1 to 32 | 4 |
| `look.gap` | Space between | 0 to 0.8 | 0 |
| `look.shape` | Shape | Square, Round, Diamond, Cross, Letters | Square |
| `look.letters` | Letters, from empty to full | text | ` .:-=+*#%@` |
| `look.pattern` | Pattern | Bayer 4×4, Bayer 2×2, Bayer 8×8, Blue noise, Newspaper, Lines, Grain, Dot size | Bayer 4×4 |
| `look.spread` | Dithering | 0 to 1 | 1 |

### Colour

| Key | What it does | Values | Default |
|---|---|---|---|
| `look.paint` | Colours | Palette, Original colours | Palette |
| `look.palette` | From dark to light | 2 to 8 colours, `"#rrggbb"` | three violets |
| `look.levels` | Steps | 2 to 16 | 4 |
| `look.brightness` | Brightness | -1 to 1 | 0 |
| `look.contrast` | Contrast | 0 to 3 | 1 |
| `look.gamma` | Gamma | 0.2 to 4 | 1 |
| `look.saturation` | Saturation | 0 to 2 | 1 |
| `look.invert` | Exchange light and dark | `true`, `false` | false |
| `look.glow` | Glow | 0 to 1 | 0 |
| `look.vignette` | Darker edges | 0 to 1 | 0 |

### Picture

| Key | What it does | Values | Default |
|---|---|---|---|
| `look.fit` | Size on the screen | Fill, Whole picture | Fill |
| `look.zoom` | Zoom | 0.25 to 5 | 1 |
| `look.x` | Sideways | -1 to 1 | 0 |
| `look.y` | Up and down | -1 to 1 | 0 |
| `look.soften` | Soften | 0 to 1 | 0 |

### Waves

| Key | What it does | Values | Default |
|---|---|---|---|
| `waves.amount` | Strength | 0 to 1.5 | 0.6 |
| `waves.speed` | Speed | 0.2 to 3 | 0.9 |
| `waves.width` | Softness | 0 to 1 | 0.3 |
| `waves.reach` | Reach | 0 to 1 | 0.6 |
| `waves.from` | They come from | A point, Left, Right, Below, Above | A point |
| `waves.x` | Point, sideways | -1 to 1 | 0 |
| `waves.y` | Point, up and down | -1 to 1 | 0 |
| `waves.bend` | Bends the picture | 0 to 1 | 0 |
| `waves.tint` | Colour of their own | 0 to 1 | 0 |
| `waves.colour` | Colour of the waves | `"#rrggbb"` | `#4fd8ff` |

### Shape of the waves

| Key | What it does | Values | Default |
|---|---|---|---|
| `waves.form` | Outline | Round, Peaks, Petals, Corners, Torn | Round |
| `waves.points` | How many | 3 to 32 | 8 |
| `waves.depth` | How pointed | 0 to 1 | 0.5 |
| `waves.turn` | Turned | -0.5 to 0.5 | 0 |
| `waves.twist` | Twisted | -1 to 1 | 0 |
| `waves.spin` | Turns with the music | -1 to 1 | 0 |
| `waves.line` | Thin lines | 0 to 1 | 0 |
| `waves.rings` | Waves for each beat | 1 to 6 | 1 |
| `waves.gap` | Space between them | 0.02 to 0.3 | 0.08 |

### Pulse

| Key | What it does | Values | Default |
|---|---|---|---|
| `pulse.bass` | Bass lights up | 0 to 1 | 0.35 |
| `pulse.sparkle` | Treble lets dots go | 0 to 1 | 0.25 |
| `pulse.zoom` | Bass comes closer | 0 to 1 | 0 |

### Water

| Key | What it does | Values | Default |
|---|---|---|---|
| `water.amount` | Strength | 0 to 1 | 0.35 |
| `water.scale` | Length of the waves | 0 to 1 | 0.4 |
| `water.speed` | Speed | 0 to 2 | 0.5 |

### Equaliser

| Key | What it does | Values | Default |
|---|---|---|---|
| `bars.style` | Drawn as | Bars, Peaks, Hills, Line, Blocks | Bars |
| `bars.edge` | Edge | Below, Above, Left, Right, Above and below, Around a point | Below |
| `bars.radius` | Size of the ring | 0 to 0.5 | 0.2 |
| `bars.x` | Point, sideways | -1 to 1 | 0 |
| `bars.y` | Point, up and down | -1 to 1 | 0 |
| `bars.spin` | Turns with the music | -1 to 1 | 0 |
| `bars.count` | How many | 4 to 128 | 48 |
| `bars.height` | Height | 0.02 to 0.6 | 0.22 |
| `bars.gap` | Space between | 0 to 0.8 | 0.3 |
| `bars.strength` | Strength | 0 to 1 | 0.8 |
| `bars.mirror` | Bass in the middle | `true`, `false` | true |
| `bars.own` | Colour of its own | `true`, `false` | false |
| `bars.colour` | Colour of the equaliser | `"#rrggbb"` | `#ff7ac0` |

### Movement

| Key | What it does | Values | Default |
|---|---|---|---|
| `motion.idle` | Without music | Stands still, Drifts slowly | Stands still |
| `motion.speed` | Speed | 0 to 2 | 0.3 |
| `motion.push` | Music makes it faster | 0 to 2 | 0.6 |
| `motion.play_in_silence` | Goes on without music | `true`, `false` | false |
| `motion.rate` | Speed of the video | 0.25 to 2 | 1 |

## The program

`%LOCALAPPDATA%\Dithpaper\config.toml`

### Music

| Key | What it does | Values | Default |
|---|---|---|---|
| `listen` | Listen to what the speakers play | `true`, `false` | true |
| `hear` | Listen to | Music and videos, Everything that sounds | Music and videos |
| `sensitivity` | Sensitivity | 0.2 to 3 | 1 |
| `smoothing` | Smoothness | 0 to 1 | 0.4 |

### Power

| Key | What it does | Values | Default |
|---|---|---|---|
| `fps` | Most frames in a second | 15 to 144 | 60 |
| `pause` | Rest | Behind a window that fills the screen, Only in full screen, as in games, Never | Behind a window that fills the screen |
| `rest_on_battery` | Rest on battery | `true`, `false` | false |

### Change by itself

| Key | What it does | Values | Default |
|---|---|---|---|
| `shuffle_minutes` | Every | 1 to 240 | 30 |
| `shuffle_favourites` | Only favourites | `true`, `false` | false |

### Program

| Key | What it does | Values | Default |
|---|---|---|---|
| `accent` | Accent | `"#rrggbb"`, `"windows"`, or nothing for violet | violet |
| `theme` | Theme | As in Windows, Dark, Light | As in Windows |
| `language` | Language | As in Windows, English, Español | As in Windows |
| `one_for_all` | The same wallpaper on every screen | `true`, `false` | true |

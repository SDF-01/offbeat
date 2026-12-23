# Worlds: a song's own effects, inside its `.ob`

An `.ob` file can carry a **world**: the places a song goes, when it goes to each, their
backdrops, artwork and moving things. Offbeat shows it whenever the song is played, on any
computer, with nothing else to install. A song without one gets the usual song worlds.

The repository's own are in `worlds/`. Start from the one closest to what you want.

## Making one

A world is a folder:

| File | What it is |
|---|---|
| `world.json` | Places, colours, section times, artwork list, particles |
| `scene.wgsl` (optional) | The backdrops, as shader functions |
| `actors.rhai` (optional) | A script that draws the moving things |
| `art/*.png` | Artwork: white on clear, 256×256, tinted by the game |

Put it into a song with:

```
offbeat --pack-world worlds/my-song "My Song.ob" "My Song with effects.ob"
```

The exit code is 0 when it worked. If something is wrong, no `.ob` is written and the reason
is in `<out.ob>.txt`. The graphics card has the last word on the shader, so also play the song
once. If the card refuses the shader the song gets the usual worlds; if the script fails its
drawings stop. Either way the details are in `last-world-error.txt` in the data folder. `cargo test` checks
every folder in `worlds/`, shader and script included.

To preview a moment, install the `.ob`, then run
`offbeat --demo watch --song N --at SECONDS` (N counts from 0 in the song list).

Inside the `.ob`, the folder is one flat zip called `world.zip`, named by `"world": "world.zip"`
in `song.json`. Offbeat 0.6 and older ignore it and just play the song.

## `world.json`

```json
{
  "format": "offbeat-world",
  "version": 1,
  "length": 103.2,
  "own_hits": true,
  "places": {
    "shore": { "scene": 10, "colors": ["#8fb8ff", "#3a6ea8", "#061428", "#fff0d0"], "name": "泡沫" },
    "fire":  { "scene": 13, "colors": ["#ff5a2a", "#ffb03a", "#0a0818", "#fff0b0"], "name": "火祭", "stamp": "炎" }
  },
  "sections": [
    { "at": 0, "place": "shore", "power": 0.2 },
    { "at": 79.2, "place": "fire", "power": 0.85, "drop": true }
  ],
  "art": { "koi": 16, "gate": 1 },
  "particles": {}
}
```

- `length`: the song's length in seconds, as the times were written. In a version of the song
  with another length, the times stretch to fit and land on bar lines. If two arrangements
  differ more than that, put the second one's `length` and `sections` in
  `timings/<song title>.json` beside `world.json`, and pack with
  `python worlds/pack.py offbeat.exe worlds/my-song "My Song.ob" "Out.ob"`.
- `own_hits`: this world's particles replace the game's sparks when a note is hit.
- `places`: `scene` is a backdrop. 0 to 9 are the game's own; 10 to 255 are drawn by your
  `scene.wgsl`. `colors` are main, second, dark background, highlight. `name` is brushed down
  both sides on arrival, `stamp` is slammed across the screen on a drop (12 characters at
  most; both obey the Japanese text switch). `spin` and `drift` turn and zoom the camera slowly.
- `sections`: in order, the first at 0. `power` (0 to 1) is how strong it is; from 0.55 the
  piano's hard chords kick the screen. `drop` makes it break in.
- `art`: each picture's name and number of frames. One frame is `gate.png`, more are
  `koi_00.png`, `koi_01.png` and on. Names use letters, digits and hyphens. 256 frames at most in all.

### Particles

Thrown by the script with `emit`. Pairs are ranges to pick from; distances are pixels, times
seconds, y points down. Everything has a default.

| Key | Meaning |
|---|---|
| `look` | `"spark"`, `"bubble"`, `"sliver"` (turning glint) or `"sprite"` |
| `art`, `frames`, `quick` | Sprites: picture, first and last frame, and the share of its life they play over |
| `vx`, `vy` or `angle`, `speed` | Starting speed, as sideways and down, or as direction (radians) and speed |
| `scatter` | Sideways spread where they start |
| `life`, `size`, `spin` | Seconds, pixels, turns in radians per second |
| `grow` | Size at the start and end of its life, as a multiple |
| `gravity`, `drag` [x, y], `wind`, `fall` | Pull, how fast it settles, to the wind and to a falling speed |
| `wobble` [push, speed] | Sideways sway |
| `opacity` | 0 to 1 |
| `ramp` [from, to] | Sparks: colours over its life, instead of the one given to `emit` |

## `scene.wgsl`

Must have:

```wgsl
fn story_scene(scene: u32, uv: vec2<f32>, q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32>
```

It returns the backdrop's colour for one pixel. `uv` runs 0 to 1 from the top left; `q` is the
same with x multiplied by `aspect`, so circles stay round; `t` is seconds. It may also have

```wgsl
fn story_bend(q: vec2<f32>, scene: u32, aspect: f32, t: f32) -> vec3<f32>
```

which returns where to look instead of `q` (xy) and extra light to add (z), for ripples and breaks.

From the game it can use:

| Name | Value |
|---|---|
| `P[0..3]` | The place's colours (`.rgb`) |
| `ST` | Seconds in this place, its power, last accent (1 fading to 0) |
| `G.hits[0..7]` | Latest notes: x (0 to 1), age in seconds, strength, pitch (0 to 1) |
| `G.prev[2].a` | Seconds since the last drop |
| `G.energy`, `G.pulse` | How busy the music is, beat pulse |
| `hash`, `vnoise`, `fbm`, `stars`, `motes`, `rot`, `sd_box` | Noise and drawing helpers in `quad.wgsl` |

The keys cover the bottom of the screen and the highway most of the middle, so keep what
matters above and to the sides, and keep it dim enough that notes stand out.

## `actors.rhai`

A script in [Rhai](https://rhai.rs/book/). Every function is optional:

| Function | When it runs |
|---|---|
| `start()` | Once, and again when the song restarts. Set up `this` here; it is kept between calls |
| `note()` | A key sounded. Adds `x`, `key` (its width), `strength` (0 to 1), `pitch`, `right` (right hand) |
| `drop()` | The song breaks open |
| `back()` | Every frame, behind the highway |
| `floor()` | Every frame, between the floor and the notes |
| `front()` | Every frame, in front of the notes |

`note` and `drop` can throw particles and change `this`, but not draw.

Always there: `w`, `h` (h is where the keys begin), `time`, `dt`, `beat` (0 to 1), `wipe` (0 to 1
as this place opens), `k` (effects level; multiply opacity by it), `ping` (last accent, fading),
`power`, `since_place`, `since_drop`, `place` (its name in `world.json`), `c0` to `c3`, `white`, `PI`.

| Call | Draws |
|---|---|
| `sprite(name, frame, x, y, size, turn, color)` | Your artwork, or the game's: ring, hexring, shard, sparkle, tile, orb, burst, shock, mandala, ripple, glyph |
| `spark(x, y, radius, stretch, turn, core, edge)` | A soft glow |
| `line(x0, y0, x1, y1, width, core, edge)` | A glowing line that tapers off at both ends |
| `curve([[x, y], ...], width, core, edge)` | An unbroken glowing line through the points |
| `ring(x, y, radius, width, color)` | A circle |
| `halo(x, y, w, h, round, soft, color)` | A soft-edged box; x and y are its top left corner |
| `block(x, y, w, h, round, top, bottom)` | A solid box with a gradient |
| `write(text, x, y, size, color)` | Text, centred |
| `emit(particle, x, y, count, force, color)` | Throws particles |

Helpers: `hex("#ff8040")`, `mix(a, b, t)`, `fade(color, opacity)`, `glow(color, strength)`,
`fract`, `hash(n)` (steady random from a number), `rand()`, `clamp(v, low, high)`, `atan2`, and
Rhai's own maths. Dividing two whole numbers gives a whole number, so write `i / 14.0`.

## What a world is not allowed to do

An `.ob` can come from a stranger, so a world can only draw.

- The script has no way to reach files, the network, other programs or the clock. It is
  stopped after 400,000 steps in one call or 6,000 shapes in a frame. A script that fails is
  switched off for the rest of the song.
- The shader may only hold plain functions. Attributes, storage, workgroup and uniform
  variables, pointers and extensions are refused. Every loop has a shared limit of 6,000 turns
  per pixel, and functions that multiply each other's work are refused.
- Pictures, text files and the whole world have size limits (8 MB each, 256 KB each, 64 MB).

This does not stop a world from being slow. A shader can stay inside the limits and still be
heavy for a weak graphics card. **Song worlds** in Options switches worlds off.

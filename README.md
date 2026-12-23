<div align="center">

<img src="assets/logo.png" width="132" alt="Offbeat logo">

# OFFBEAT

### Learn the song. Then play it like a boss fight.

A piano trainer that plays like an arcade rhythm game.<br>
Plug in your keyboard, pick a song, and hit the notes as they fly down a 3D highway.

<br>

[![Download for Windows](https://img.shields.io/badge/Download-Offbeat.exe-ff7a2f?style=for-the-badge&logo=windows11&logoColor=white)](https://github.com/SDF-01/offbeat/releases/latest/download/Offbeat.exe)

[![Latest release](https://img.shields.io/github/v/release/SDF-01/offbeat?style=flat-square&color=2f86ff&label=release)](https://github.com/SDF-01/offbeat/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/SDF-01/offbeat/build.yml?style=flat-square&label=build)](https://github.com/SDF-01/offbeat/actions/workflows/build.yml)
![Windows 11](https://img.shields.io/badge/Windows-11-0b1030?style=flat-square)
![Built with Rust](https://img.shields.io/badge/built%20with-Rust-0b1030?style=flat-square&logo=rust)

<br>

<img src="docs/media/gameplay.gif" width="820" alt="Notes flying down the highway toward the piano keys">

</div>

<br>

## One file. No install. Just play.

Offbeat is a single `Offbeat.exe`. Download it, double-click it, play. It is a native Windows program, so it starts in a window of its own with no browser and no account.

No piano nearby? The computer keys **A** to **L** play notes, so you can try it right away.

<br>

## The highway

<img src="docs/media/gameplay-chords.jpg" alt="A jazz voicing drill: four held notes in the left hand, a run in the right">

| | |
|---|---|
| **Two hands, two colours** | Warm notes are your left hand, cool notes are your right. You always know which hand plays what. |
| **Finger numbers and note names** | Every note carries the finger to use and its letter. Turn either off once you know the piece. |
| **A floor that keeps time** | Each beat is a band of light sliding toward the keys. Each bar is a gate you fly through. |
| **You see the hit coming** | Brackets close in on the key and meet at the exact moment to strike. Chords are tied together so they read as one shape. |
| **Hits feel like hits** | A clean strike fires a bolt back up the lane and sends ripples across the floor. Combos build heat. |

<br>

## Three ways to learn a song

| Mode | What it does |
|---|---|
| **Watch** | The game plays the piece for you. Listen, and see where your hands go. |
| **Practice** | The song waits. Nothing moves until you press the right keys. |
| **Play** | Real time, scored and ranked. |

In any mode you can take **one hand at a time** while the game plays the other, **slow the tempo**, and **loop a hard passage** until it sticks. All of it lives in one pause menu: press **Esc**.

<img src="docs/media/pause-menu.jpg" alt="The pause menu: mode, hands, tempo, loop, note labels, piano sound and volume">

<br>

## 445 exercises built in

<img src="docs/media/songs.jpg" alt="The song select carousel">

Seven shelves take you from a first one-octave scale to fast two-hand work:

**Basics · Scales · Arpeggios · Technique · Virtuoso · Power · Jazz**

Each one is graded by level, so there is always a next step.

<br>

## Bring your own music

<img src="docs/media/import.jpg" alt="The Import screen">

| You have | Offbeat does |
|---|---|
| **An Offbeat song** (`.ob`) | Installs the piano part together with its backing track, cover art and its own effects. Drop it on the window or double-click it. |
| **A MIDI file** | Plays it as written. Drop it on the window. |
| **MusicXML** (`.musicxml`, `.mxl`) | Reads both staves into left and right hands. |
| **A PDF or photo of sheet music** | Reads the page into a playable song. Clean printed scores work best. |
| **An audio file** | Listens to it and writes the notes out. |
| **A YouTube link** | Turns a piano video into a piece you can learn. |

### Backing tracks

A song can carry a recording of the other instruments. Press **Esc** while playing and switch **Backing track** on or off, with its own volume. It keeps time with you: slow the tempo and the band slows down without changing key, pause and it stops, skip or loop and it follows. Add one to your own song with **+ Backing track** in the song list, and share the pair as one file with **Save as .ob**.

With a backing track playing, **beat effects** follow the music: the highway jolts on kicks, the picture flickers on snares, and drops set off a quake. The keyboard never moves. **Song worlds** give every section of a song (each eight bars, and each drop) its own backdrop, colours and camera move. A new world opens out of the centre. Both can be turned off in Options.

An `.ob` file is a zip holding `song.json` (`format: "offbeat-song"`, `version`, `title`, `midi`, `backing`, `backing_offset` in seconds, `cover`, `world`), the piano part as `piano.mid`, the backing track as MP3, WAV or M4A, and optional cover art (PNG or JPEG) shown before the song starts. It can also carry the song's **own world** as `world.zip`: backdrops, artwork and animation made for that song, timed to its sections. [How to make one](docs/worlds.md).

Imported audio can become a **piano arrangement** (melody over a flowing left hand) or the **exact notes** it heard.

Only import music you have the right to use.

<br>

## Sounds like a piano

Five voices are built in: **Concert Grand**, **Soft Felt**, **Bright Stage**, **Warm Upright** and **Electric**. Want a sampled grand? Add any `.sf2` soundbank in Options and it shows up next to them.

<img src="docs/media/options.jpg" alt="Options: piano, sound, volume, room and timing calibration">

There is also a **timing calibration** that measures the delay between your piano and the game, so a hit that feels on time is judged on time.

<br>

## Scoring

| Judgment | Window |
|---|---|
| **Perfect** | within 45 ms |
| **Great** | within 90 ms |
| **Good** | within 140 ms |

Your accuracy sets your rank: **S** at 95%, **A** at 90%, **B** at 80%, **C** at 70%, and **D** below that.

<br>

## Six looks

<img src="docs/media/home.jpg" alt="The home screen in the Ember theme">

Moonlight, Sakura Night, Ember, Aurora, Neon Tokyo and Monochrome. Each one changes the backdrop, the highway and the note colours. Effects have their own strength slider, and there is a flat 2D highway if you prefer it.

<br>

## Get started

1. **[Download Offbeat.exe](https://github.com/SDF-01/offbeat/releases/latest/download/Offbeat.exe)** from the latest release.
2. Double-click it.
3. Plug in a MIDI keyboard. Offbeat finds it by itself.
4. Pick a song and press **Start**.

> **Windows may warn you the first time.** The file is not code-signed yet, so SmartScreen can show "Windows protected your PC". Choose **More info**, then **Run anyway**.

**You need:** Windows 11 (64-bit). A MIDI keyboard is recommended but not required.

<br>

## Keys

| Key | Does |
|---|---|
| **Esc** or **Space** | Pause menu |
| **← →** | Move a bar back or forward |
| **↑ ↓** | Tempo up or down |
| **R** | Restart |
| **Backspace** (in the menu) | Back to song select |
| **A** to **L** | Play notes without a piano |

<br>

## For AI assistants: write arrangements straight into the game

Offbeat can act as a [Model Context Protocol](https://modelcontextprotocol.io) server, so an assistant such as Claude can listen to a recording, write a two-hand arrangement and hand it to the running game.

```json
{
  "mcpServers": {
    "offbeat": {
      "command": "C:\\path\\to\\Offbeat.exe",
      "args": ["--mcp"]
    }
  }
}
```

| Tool | What it does |
|---|---|
| `listen` | Hears an audio file or link and reports tempo, bars, chords and notes |
| `draft_arrangement` | Produces a first two-hand draft to edit |
| `add_song` | Sends a finished arrangement to the game and checks it is playable |
| `list_songs` / `get_song` | Reads the songs already in your library |

<br>

## Build it yourself

You need [Rust](https://rustup.rs) with the MSVC toolchain on Windows.

```powershell
cargo build --release
```

The game is `target\release\offbeat.exe`. Run the tests with `cargo test --release`.

Pushing a tag such as `v0.2.0` builds the game on GitHub and publishes it as a release.

<br>

## Credits

- Audio is turned into notes with the [Basic Pitch](https://github.com/spotify/basic-pitch) model by Spotify (Apache 2.0), which ships inside the game.
- Sheet music is read by [Audiveris](https://github.com/Audiveris/audiveris). Offbeat downloads it the first time you import a score; it is not bundled.
- YouTube links are fetched with [yt-dlp](https://github.com/yt-dlp/yt-dlp), also downloaded on first use.

<div align="center">
<br>
<sub>Offbeat is an early release. If something breaks, please open an issue.</sub>
</div>

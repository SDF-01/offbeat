# Decor art sources

Background decorations for Offbeat. Every picture is white on a transparent background, 256×256 PNG,
so the game can tint it with a world's colours. `_sheet.png` is a contact sheet for people and is not
used by the game.

| Files | Made with | Source |
|---|---|---|
| ring, hexring, shard, sparkle, tile, orb | VectorCraft | `*.svg`, rendered with `vectorcraft-cli convert X.svg X.png --width 256 --background transparent` |
| burst_00..15, shock_00..15 | EffectCraft | `fx.jsx` builds `fx.ecproj`; each frame is `effectcraft-cli render-frame --project fx.ecproj --comp burst --frame N --transparent` |
| mandala_00..15, ripple_00..15, glyph_00..15 | AniCraft | `anicraft_flipbooks.py OUTDIR` writes command scripts; `anicraft-cli run DOC.anicraft SCRIPT.json` builds the document and exports its frames; `*.anicraft` are the documents |
| jelly_00..15, koi_00..15, snow_00..15, shatter_00..15 | Python and Pillow | `python3 story_art.py`. Not part of the game: they go into `worlds/drowning-love/art` and `worlds/frostbound/art`, and travel in those songs' `.ob` files |
| rose, blot, petal, blossom, knot, guitar, quaver, beam, pick, runner, jersey, dog, leaf, cosmos, hydrangea, nanohana, canary, feather, clef, drifter | Python and Pillow | `python3 anime_art.py`. Not part of the game either: they go into the `art` folders of `worlds/asphyxia`, `dream-lantern`, `climbers-high`, `run-with-the-wind` and `canarias-song` |

Flipbooks are 16 frames at 16 fps. Mandala, ripple, jelly and koi loop seamlessly; burst, shock, glyph, snow and shatter play once.

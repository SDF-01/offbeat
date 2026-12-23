"""Puts a world into a song: python worlds/pack.py OFFBEAT WORLD SONG.ob OUT.ob

The same as `offbeat --pack-world`, except that a world can hold section times for more than
one arrangement of its song. If WORLD/timings has a file named after the song's title, its
`length` and `sections` are used instead of the ones in world.json.
"""

import json
import pathlib
import shutil
import subprocess
import sys
import tempfile
import zipfile

offbeat, world, song, out = sys.argv[1], *map(pathlib.Path, sys.argv[2:5])
title = json.loads(zipfile.ZipFile(song).read("song.json"))["title"]
times = world / "timings" / f"{title}.json"
with tempfile.TemporaryDirectory() as tmp:
    folder = pathlib.Path(tmp) / world.name
    shutil.copytree(world, folder)
    if times.exists():
        main = json.loads((folder / "world.json").read_text("utf-8"))
        main.update(json.loads(times.read_text("utf-8")))
        (folder / "world.json").write_text(json.dumps(main, ensure_ascii=False), "utf-8")
    if subprocess.run([offbeat, "--pack-world", str(folder), str(song), str(out)]).returncode:
        sys.exit(pathlib.Path(f"{out}.txt").read_text("utf-8"))
print(f"{title}: packed with {times if times.exists() else world / 'world.json'}")

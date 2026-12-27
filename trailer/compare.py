"""Builds the video that shows Gemasoft's game and ours side by side:
compare.py CLIPS-FOLDER FONTS-FOLDER OUT.mp4 HIS-VIDEO [frame ...]
With frame numbers, saves those as pictures next to OUT.mp4 instead."""

import os, subprocess, sys

theirs, wanted = sys.argv[4], [int(n) for n in sys.argv[5:]]
del sys.argv[4:]  # the trailer reads the rest
import numpy as np
from PIL import Image
import make
from make import BERRY, END, FPS, H, HAZE, PINK, SECTION, TITLE, W, WIPE, font, text

# Heading, our clip, patterns of the song it lasts, and where his clip starts, in seconds
PARTS = [("Tiles", "tiles", 1, 9.5), ("Fog", "fog", 1, 13.0), ("Everything", "all", 2, 3.1)]
STARTS = [TITLE + SECTION * sum(p[2] for p in PARTS[:i]) for i in range(len(PARTS) + 1)]
TOTAL = STARTS[-1] + END
ZOOM = 3
OURS = (1440 - 128 * ZOOM, 67 * ZOOM)
HIS = (480 - 360, 216, 720, 639)  # his pixels as big as ours

make.TAGLINE = text(["Side by side with Gemasoft’s video"], font("MochiyPopOne", 58), BERRY, 90)
HEADS = [text([p[0]], font("MochiyPopOne", 84), BERRY, 110) for p in PARTS]
NAMES = [text([n], font("MPLUSRounded1cwght800", 46), BERRY, 64) for n in ("Gemasoft", "BUNNY BLAST")]


def room():
    px = np.empty((360, 640, 3), np.uint8)
    px[:] = make.rgb(HAZE)
    make.cloth(px, 67 + 196)  # it goes on where the game's own ends
    return make.grow(px, ZOOM)


ROOM = room()


class Video:
    """His clip from some second on, at our frame rate"""

    def __init__(self, start):
        size = f"{HIS[2]}x{HIS[3]}"
        cmd = f"ffmpeg -v error -ss {start} -i {theirs} -vf fps={FPS},crop=iw-8:ih-8,scale={size.replace('x', ':')}"
        cmd += ":flags=lanczos -f rawvideo -pix_fmt rgb24 -"
        self.run = subprocess.Popen(cmd.split(), stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        self.at, self.px = -1, None

    def frame(self, n):
        while self.at < n:
            raw = self.run.stdout.read(HIS[2] * HIS[3] * 3)
            if len(raw) == HIS[2] * HIS[3] * 3:
                self.px = np.frombuffer(raw, np.uint8).reshape(HIS[3], HIS[2], 3)
            self.at += 1
        return self.px


films = {}


def side_by_side(part, t):
    _, clip, _, start = PARTS[part]
    if part not in films:
        films[part] = make.Film(clip), Video(start)
    ours, his = films[part]
    px = ROOM.copy()
    x, y, w, h = HIS
    px[y - 9 : y + h + 9, x - 9 : x + w + 9] = 255
    px[y : y + h, x : x + w] = his.frame(t)
    x, y = OURS
    px[y : y + 240 * ZOOM, x : x + 256 * ZOOM] = make.grow(ours.frame(t), ZOOM)
    make.blend(px, HEADS[part], (W - HEADS[part].width) // 2, 24)
    for name, middle in zip(NAMES, (480, 1440)):
        make.blend(px, name, middle - name.width // 2, 136)
    return px


def scene(n):
    if n < TITLE:
        return make.title(n)
    if n >= STARTS[-1]:
        return make.ending(n - STARTS[-1])
    part = sum(n >= s for s in STARTS) - 1
    return side_by_side(part, n - STARTS[part])


def frame(n):
    px = scene(n)
    for cut in STARTS:
        d = n - cut
        if -WIPE <= d < WIPE:
            k = (-d if d < 0 else d + 1) / WIPE
            hole, rim = make.heart_masks(k * k)
            px = px * hole + 255 * (rim - hole) + make.rgb(PINK) * (1 - rim)
            px = (px + 0.5).astype(np.uint8)
    left = (TOTAL - 1 - n) / 24
    if left < 1:
        px = (px * left + make.rgb(HAZE) * (1 - left)).astype(np.uint8)
    return px


if __name__ == "__main__":
    out = make.out
    if wanted:
        for n in wanted:
            Image.fromarray(frame(n)).save(f"{out}-{n:04d}.png")
        raise SystemExit
    # the trailer's encoder and sound, with these scenes
    make.frame, make.TOTAL, make.MAIN = frame, TOTAL, STARTS[-1] - TITLE
    make.CLIPS = [(p[1], s, SECTION * p[2]) for p, s in zip(PARTS, STARTS)]
    make.build()

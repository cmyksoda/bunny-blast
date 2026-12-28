"""Builds the video that shows Gemasoft's game and version 2 of ours side by side:
compare.py CLIPS-FOLDER FONTS-FOLDER OUT.mp4 HIS-VIDEO [frame ...]
With frame numbers, saves those as pictures next to OUT.mp4 instead."""

import math, os, subprocess, sys

theirs, wanted = sys.argv[4], [int(n) for n in sys.argv[5:]]
del sys.argv[4:]  # the trailer reads the rest
import numpy as np
from PIL import Image
import make
from make import BERRY, END, FPS, H, HAZE, PAPER, PINK, SECTION, TITLE, W, WIPE, ease, font, text
from pixels import Sprite
from sticker import sticker

PATTERNS = 3  # of the song, as long as his video
LENGTH = SECTION * PATTERNS
TOTAL = TITLE + LENGTH + END
ZOOM = 3
OURS = (1440 - 128 * ZOOM, 30 * ZOOM)
HIS = (480 - 360, 105, 720, 639)  # his pixels as big as ours

# What the cards say, one after the other
CARDS = [
    (
        "Tiles",
        "Version 1 had stripes, hearts, and plain colors on its walls. Now they have bunny portraits and ice cream windows.",
    ),
    (
        "Fog",
        "The old haze started a couple of steps away. Now it starts later and builds up slowly, so you can see about 50% farther.",
    ),
    (
        "A new level",
        "The hallway goes around a bend now, and there’s a pool to wade through, a low passage, a step to climb, and bunnies on the doors.",
    ),
    (
        "Speed",
        "It still runs at 20 frames per second. Version 1 doubled up columns in 1 of 4 views to keep up, and now it almost never does.",
    ),
]
CARD = LENGTH // len(CARDS)
CARD_AT = (232, 836, 1456, 216)

make.TAGLINE = text(["Side by side with Gemasoft’s video"], font("MochiyPopOne", 58), BERRY, 90)
NAMES = [
    text([n], font("MPLUSRounded1cwght800", 46), BERRY, 64) for n in ("Gemasoft", "BUNNY BLAST v2")
]


# ---------------------------------------------------------------- the title, and the slap

SLAP = 116  # when the sticker hits
FALL = 9  # frames it takes to get there
SPOT = (322, 124)
BITS = [
    (k * math.tau / 11 + 0.3, 1 + (k * 7 % 5) / 6, (PINK, "#ffd34d", "#c56fff")[k % 3])
    for k in range(11)
]


def title(f):
    """The trailer's title, but a sticker lands on it and knocks the logo a little"""
    t = f - SLAP
    if t < -FALL:
        return make.title(f)
    jolt = round(5 * math.exp(-t / 5) * math.cos(t * 1.5)) if t >= 0 else 0
    px = make.title(f, jolt)
    before = px[::5, ::5]
    after = before.copy()
    x, y = SPOT
    if t < 0:  # it comes from behind the viewer
        k = -t / FALL
        size = 1 + 3.2 * k**1.4
        sticker(after, x + 26 * k, y - 30 * k, size, size)
    else:
        if t < 30:
            for angle, speed, color in BITS:
                r = 30 + 34 * speed * ease(t / 26)
                at = x + 1.25 * r * math.cos(angle), y + r * math.sin(angle) + t * t / 60
                make.paste(after, make.heart_art(color), round(at[0]) - 3, round(at[1]) - 3)
        give = math.exp(-t / 5) * math.cos(t * 0.9)
        sticker(after, x, y + jolt, 1 + 0.16 * give, 1 - 0.2 * give)
    # the words are finer than the sticker's pixels, so only what it covers is replaced
    new = make.grow((after != before).any(2), 5)
    px[new] = make.grow(after, 5)[new]
    return px


def slap(rate):
    """The sound of it: a short clap of noise over a thump"""
    t = np.arange(round(rate * 0.22)) / rate
    noise = np.random.default_rng(2).uniform(-1, 1, len(t))
    clap = noise * (np.exp(-t * 90) + 0.35 * np.exp(-((t - 0.012) ** 2) / 2e-5))
    thump = np.sin(math.tau * (150 * t - 260 * t * t)) * np.exp(-t * 26)
    return (1.1 * clap + 1.3 * thump).astype(np.float32)


# ---------------------------------------------------------------- both games


def card(n):
    wide, tall = CARD_AT[2] // 4, CARD_AT[3] // 4
    s = Sprite(wide, tall)
    box = (s.x > 1) & (s.x < wide - 1) & (s.y > 1) & (s.y < tall - 1)
    corner = (np.minimum(s.x, wide - s.x) + np.minimum(s.y, tall - s.y)) > 5
    s.fill(box & corner, PAPER, BERRY)
    im = s.image(4)
    name, words = CARDS[n]
    body = font("MPLUSRounded1cwght500", 40)
    im.alpha_composite(text([name], font("MochiyPopOne", 48), BERRY, 66), (48, 18))
    im.alpha_composite(text(make.wrap(words, body, im.width - 100), body, BERRY, 56), (50, 88))
    return im


DECK = [card(n) for n in range(len(CARDS))]


def room():
    px = np.empty((360, 640, 3), np.uint8)
    px[:] = make.rgb(HAZE)
    make.cloth(px, 30 + 196)  # it goes on where the game's own ends
    return make.grow(px, ZOOM)


ROOM = room()


class Video:
    """His clip at our frame rate"""

    def __init__(self):
        cmd = f"ffmpeg -v error -i {theirs} -vf fps={FPS},crop=iw-8:ih-8,scale={HIS[2]}:{HIS[3]}"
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


films = []
FLIP = 9


def side_by_side(t):
    if not films:
        films.extend((make.Film("walk"), Video()))
    ours, his = films
    px = ROOM.copy()
    x, y, w, h = HIS
    px[y - 9 : y + h + 9, x - 9 : x + w + 9] = 255
    px[y : y + h, x : x + w] = his.frame(t)
    x, y = OURS
    px[y : y + 240 * ZOOM, x : x + 256 * ZOOM] = make.grow(ours.frame(t), ZOOM)
    for name, middle in zip(NAMES, (480, 1440)):
        make.blend(px, name, middle - name.width // 2, 18)
    # the card turns over to the next one
    n, k = divmod(t, CARD)
    turn = (
        min(k, CARD - 1 - k if n + 1 < len(CARDS) else FLIP, FLIP) / FLIP
        if n or k >= CARD - FLIP
        else 1
    )
    face, tall = DECK[n], CARD_AT[3]
    if turn < 1:
        tall = max(8, round(tall * math.sin(turn * math.pi / 2) / 4) * 4)
        face = face.resize((face.width, tall), Image.BILINEAR)
    make.blend(px, face, CARD_AT[0], CARD_AT[1] + (CARD_AT[3] - tall) // 2)
    return px


# ---------------------------------------------------------------- putting it together


def scene(n):
    if n < TITLE:
        return title(n)
    if n < TITLE + LENGTH:
        return side_by_side(n - TITLE)
    return make.ending(n - TITLE - LENGTH)


def frame(n):
    px = scene(n)
    for cut in (TITLE, TITLE + LENGTH):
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
    make.frame, make.TOTAL, make.MAIN = frame, TOTAL, LENGTH
    make.CLIPS, make.EXTRA = [("walk", TITLE, LENGTH)], [(slap, SLAP)]
    make.build()

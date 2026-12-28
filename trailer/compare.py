"""Builds the video that shows Gemasoft's game and version 2 of ours side by side:
compare.py CLIPS-FOLDER FONTS-FOLDER OUT.mp4 THEIR-VIDEO [frame ...]
With frame numbers, saves those as pictures next to OUT.mp4 instead."""

import math, subprocess, sys
import numpy as np
from PIL import Image
import scenes
from pixels import Sprite
from scenes import BERRY, END, FPS, HAZE, PAPER, PINK, SECTION, TITLE, ease, font, text
from sticker import sticker

video = sys.argv[4]
PATTERNS = 3  # of the song, as long as their video
LENGTH = SECTION * PATTERNS
ZOOM = 3
OURS = (1440 - 128 * ZOOM, 30 * ZOOM)
THEIRS = (480 - 360, 105, 720, 639)  # their pixels as big as ours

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

scenes.TAGLINE = text(["Side by side with Gemasoft’s video"], font("MochiyPopOne", 58), BERRY, 90)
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
        return scenes.title(f)
    jolt = round(5 * math.exp(-t / 5) * math.cos(t * 1.5)) if t >= 0 else 0
    px = scenes.title(f, jolt)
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
                scenes.paste(after, scenes.heart_art(color), round(at[0]) - 3, round(at[1]) - 3)
        give = math.exp(-t / 5) * math.cos(t * 0.9)
        sticker(after, x, y + jolt, 1 + 0.16 * give, 1 - 0.2 * give)
    # the words are finer than the sticker's pixels, so only what it covers is replaced
    new = scenes.grow((after != before).any(2), 5)
    px[new] = scenes.grow(after, 5)[new]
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
    im.alpha_composite(text(scenes.wrap(words, body, im.width - 100), body, BERRY, 56), (50, 88))
    return im


DECK = [card(n) for n in range(len(CARDS))]


def room():
    px = np.empty((360, 640, 3), np.uint8)
    px[:] = scenes.rgb(HAZE)
    scenes.cloth(px, 30 + 196)  # it goes on where the game's own ends
    return scenes.grow(px, ZOOM)


ROOM = room()


class Video:
    """Their clip at our frame rate"""

    def __init__(self):
        cmd = (
            f"ffmpeg -v error -i {video} -vf fps={FPS},crop=iw-8:ih-8,scale={THEIRS[2]}:{THEIRS[3]}"
        )
        cmd += ":flags=lanczos -f rawvideo -pix_fmt rgb24 -"
        self.run = subprocess.Popen(cmd.split(), stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        self.at, self.px = -1, None

    def frame(self, n):
        while self.at < n:
            raw = self.run.stdout.read(THEIRS[2] * THEIRS[3] * 3)
            if len(raw) == THEIRS[2] * THEIRS[3] * 3:
                self.px = np.frombuffer(raw, np.uint8).reshape(THEIRS[3], THEIRS[2], 3)
            self.at += 1
        return self.px


films = []
FLIP = 9


def side_by_side(t):
    if not films:
        films.extend((scenes.Film("walk"), Video()))
    ours, theirs = films
    px = ROOM.copy()
    x, y, w, h = THEIRS
    px[y - 9 : y + h + 9, x - 9 : x + w + 9] = 255
    px[y : y + h, x : x + w] = theirs.frame(t)
    x, y = OURS
    px[y : y + 240 * ZOOM, x : x + 256 * ZOOM] = scenes.grow(ours.frame(t), ZOOM)
    for name, middle in zip(NAMES, (480, 1440)):
        scenes.blend(px, name, middle - name.width // 2, 18)
    # the card turns over to the next one
    n, k = divmod(t, CARD)
    since = k if n else FLIP
    until = CARD - 1 - k if n + 1 < len(CARDS) else FLIP
    turn = min(since, until, FLIP) / FLIP
    face, tall = DECK[n], CARD_AT[3]
    if turn < 1:
        tall = max(8, round(tall * math.sin(turn * math.pi / 2) / 4) * 4)
        face = face.resize((face.width, tall), Image.BILINEAR)
    scenes.blend(px, face, CARD_AT[0], CARD_AT[1] + (CARD_AT[3] - tall) // 2)
    return px


# ---------------------------------------------------------------- putting it together


def scene(n):
    if n < TITLE:
        return title(n)
    if n < TITLE + LENGTH:
        return side_by_side(n - TITLE)
    return scenes.ending(n - TITLE - LENGTH)


def frame(n):
    px = scenes.wipe(scene(n), n, (TITLE, TITLE + LENGTH))
    return scenes.fade(px, TITLE + LENGTH + END - 1 - n)


wanted = [int(n) for n in sys.argv[5:]]
for n in wanted:
    Image.fromarray(frame(n)).save(f"{scenes.out}-{n:04d}.png")
if not wanted:
    scenes.build(frame, LENGTH, [("walk", TITLE, LENGTH)], [(slap, SLAP)])

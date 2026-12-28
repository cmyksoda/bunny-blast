"""Builds the trailer: make.py CLIPS-FOLDER FONTS-FOLDER OUT.mp4 [frame ...]
With frame numbers, saves those as pictures next to OUT.mp4 instead."""

import math, os, random, subprocess, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from girls import jaxi, jaxi_side, mio, mio_side, together
from pixels import Sprite, rgba

clips, fonts, out = sys.argv[1:4]
here = os.path.dirname(os.path.abspath(__file__))
W, H, FPS = 1920, 1080, 60
SECTION = 384  # video frames in one pattern of the game's song
END = 590
HAZE, PAPER, PINK, BERRY = "#ffc3f0", "#fff3fb", "#ff66cb", "#600135"
CLOTH = [
    ("#ff66cb", 6),
    ("#ffffff", 2),
    ("#edc7ff", 6),
    ("#ffffff", 2),
    ("#b1f3cc", 6),
    ("#ffffff", 2),
    ("#ffd9a0", 6),
    ("#ffffff", 2),
]

MENU = [
    (
        "engine",
        "Doom-style engine on the NES + MMC5",
        "The walls can slant, and the NES works out every view live. The MMC5 is the same chip that’s in Castlevania III.",
    ),
    (
        "movement",
        "Full range of movement",
        "You can walk, strafe, back up, and spin all the way around. If you bump into a wall, you just slide along it.",
    ),
    (
        "heights",
        "Variable height floors and ceilings (with different textures!)",
        "We start down in a pit, climb out, and go under a low doorway. Floors come in checks or gingham, and ceilings in stars or a trellis.",
    ),
    ("fog", "Distance fog (!!!)", "Far away stuff melts into pink haze. It’s very cute fog."),
    ("bob", "Even has the head bobble", "The view bobs while you walk, and so does your wand."),
    (
        "love",
        "A really smooth 20 FPS",
        "I timed 11,712 views, and every one of them ran at 20. A third of those had four grumpy imps up close.",
    ),
]
TITLE = SECTION
MAIN = SECTION * len(MENU)
CLIPS = [(m[0], TITLE + n * SECTION, SECTION) for n, m in enumerate(MENU)]
TOTAL = TITLE + MAIN + END
EXTRA = []  # more sounds, as functions of the sample rate, with the frame each one starts on


def ease(t):
    t = min(max(t, 0.0), 1.0)
    return 1 - (1 - t) ** 4


def rgb(c):
    return np.array(rgba(c)[:3], np.uint8)


def grow(px, zoom):
    return px.repeat(zoom, 0).repeat(zoom, 1)


def paste(px, art, x, y):
    """Puts RGBA pixel art on an RGB array, whole pixels, clipped"""
    a = np.asarray(art)
    x0, y0, x1, y1 = (
        max(x, 0),
        max(y, 0),
        min(x + a.shape[1], px.shape[1]),
        min(y + a.shape[0], px.shape[0]),
    )
    if x0 < x1 and y0 < y1:
        part = a[y0 - y : y1 - y, x0 - x : x1 - x]
        solid = part[..., 3] > 127
        px[y0:y1, x0:x1][solid] = part[solid][:, :3]


def blend(px, art, x, y, alpha=1.0):
    """Puts smooth RGBA art (text) on an RGB array"""
    a = np.asarray(art, np.float32)
    x0, y0, x1, y1 = (
        max(x, 0),
        max(y, 0),
        min(x + a.shape[1], px.shape[1]),
        min(y + a.shape[0], px.shape[0]),
    )
    if x0 < x1 and y0 < y1 and alpha > 0:
        part = a[y0 - y : y1 - y, x0 - x : x1 - x]
        k = part[..., 3:] / 255 * alpha
        px[y0:y1, x0:x1] = (px[y0:y1, x0:x1] * (1 - k) + part[..., :3] * k + 0.5).astype(np.uint8)


def font(name, size):
    return ImageFont.truetype(f"{fonts}/{name}.ttf", size)


def text(lines, face, color, gap, center=False):
    """Lines of text as one picture"""
    draw = ImageDraw.Draw(Image.new("L", (1, 1)))
    wide = max(math.ceil(draw.textlength(l, face)) for l in lines) + 8
    im = Image.new("RGBA", (wide, gap * len(lines) + 20), color + "00")
    draw = ImageDraw.Draw(im)
    for i, l in enumerate(lines):
        x = (wide - draw.textlength(l, face)) / 2 if center else 4
        draw.text((x, i * gap), l, color, face)
    return im


def wrap(words, face, width):
    """Lines no wider than `width`, as even as they can be without adding one"""
    draw = ImageDraw.Draw(Image.new("L", (1, 1)))

    def fill(limit):
        lines = [""]
        for w in words.split(" "):
            longer = (lines[-1] + " " + w).strip()
            if draw.textlength(longer, face) <= limit:
                lines[-1] = longer
            else:
                lines.append(w)
        return lines

    best = fill(width)
    while True:
        width -= 8
        lines = fill(width)
        if len(lines) > len(best) or max(draw.textlength(l, face) for l in lines) > width:
            return best
        best = lines


def heart_art(color, line=BERRY, empty=False):
    rows = [".oo.oo.", "ohhocco", "ohcccco", "occccco", ".occco.", "..oco..", "...o..."]
    s = Sprite(7, 7)
    s.art(
        0, 0, rows, {"o": line, "c": PAPER if empty else color, "h": PAPER if empty else "#ffe0f2"}
    )
    return s.image()


def cloth(px, top, first=0):
    """The game's lace and stripes from row `top` to the bottom"""
    px[top : top + 8] = rgb(HAZE)
    for y in range(8):
        for x in range(px.shape[1]):
            if math.hypot(x % 8 - 3.5, y - 7.5) < 4.2:
                px[top + y, x] = rgb("#ffffff")
    y = top + 8
    px[y : y + 2] = rgb(HAZE)
    y += 2
    n = 0
    while y < px.shape[0]:
        color, tall = CLOTH[n % len(CLOTH)]
        px[y : y + tall] = rgb(color)
        y, n = y + tall, n + 1


# ---------------------------------------------------------------- the title

random.seed(3)
CLOUD = Sprite(40, 18)
CLOUD.fill(
    CLOUD.ellipse(11, 12, 9, 6) | CLOUD.ellipse(20, 8, 9, 8) | CLOUD.ellipse(30, 12, 8.5, 6),
    "#ffffff",
)
CLOUD.px[CLOUD.y > 15] = 0


def pixel_logo():
    im = (
        Image.open(f"{here}/../web/icons/logo.png")
        .convert("RGBA")
        .resize((226, 124), Image.NEAREST)
    )
    px = np.array(im)
    few = np.array(
        [rgba(c)[:3] for c in ("#ff66cb", "#600135", "#ffffff", "#c56fff", "#310499")], int
    )
    near = ((px[..., None, :3].astype(int) - few) ** 2).sum(-1).argmin(-1)
    px[..., :3] = few[near]
    px[..., 3] = np.where(px[..., 3] > 127, 255, 0)
    return px


LOGO = pixel_logo()
TAGLINE = text(["A DOOM-inspired tech demo for the NES"], font("MochiyPopOne", 58), BERRY, 90)
DRIFT = [
    (
        random.randrange(384),
        random.randrange(216),
        random.uniform(0.12, 0.3),
        random.choice((PINK, "#c56fff")),
    )
    for _ in range(16)
]


def title(f, jolt=0):
    px = np.empty((216, 384, 3), np.uint8)
    px[:] = rgb(HAZE)
    for x, y, speed, color in DRIFT:
        y = int((y - f * speed) % 230) - 10
        if y < 142:  # not across the words
            paste(px, heart_art(color, color), x, y)
    paste(px, CLOUD.image(), 14 + f // 24, 132)
    paste(px, CLOUD.image(), 330 - f // 30, 118)
    x = np.arange(384)
    for shift, base, tall, wave, color in (
        (40, 191, 8, 60, "#b1f3cc"),
        (0, 197, 9, 75, "#edc7ff"),
    ):
        top = base - tall * np.sin((x + shift) / wave * 2)
        rows = np.arange(216)[:, None]
        hill = rows >= top
        checks = ((x // 6 + rows // 6) % 2).astype(bool)
        px[hill] = rgb("#ffffff")
        px[hill & checks] = rgb(color)
    rise = round((1 - ease(f / 46)) * 190)
    paste(px, LOGO, 79, 24 + rise + jolt + (1 if f > 90 and f % 48 < 24 else 0))
    big = grow(px, 5)
    t = ease((f - 48) / 30)
    blend(big, TAGLINE, (W - TAGLINE.width) // 2, 782 + round(24 * (1 - t)), t)
    return big


# ---------------------------------------------------------------- the menu

GAME_X, GAME_Y = 16, 15  # where the game's picture sits, in its own pixels
CARD = (1146, 88, 1846, 884)  # the menu's place on the table


def room():
    """The game's own wall and tablecloth, as wide as the video"""
    px = np.empty((270, 480, 3), np.uint8)
    px[:] = rgb(HAZE)
    cloth(px, GAME_Y + 200)
    return px


ROOM = room()


def page(n):
    """One page of the menu: what he asked for, a word about it, and the hearts so far"""
    wide, tall = (CARD[2] - CARD[0]) // 4, (CARD[3] - CARD[1]) // 4
    s = Sprite(wide, tall)
    box = (s.x > 1) & (s.x < wide - 1) & (s.y > 1) & (s.y < tall - 1)
    corner = (np.minimum(s.x, wide - s.x) + np.minimum(s.y, tall - s.y)) > 5
    s.fill(box & corner, PAPER, BERRY)
    # a line of lace along the top
    lace = (np.hypot(s.x % 8 - 4, s.y - 3) < 4.4) & (s.y > 2) & box & corner
    s.fill(lace, "#ffd3ec")
    im = s.image(4)
    pad, bottom = 52, im.height - 150
    _, name, words = MENU[n]
    body_face = font("MPLUSRounded1cwght500", 40)
    body = wrap(words, body_face, im.width - 2 * pad)
    for size in range(62, 40, -2):  # the biggest title that leaves room for the rest
        title_face = font("MochiyPopOne", size)
        head = wrap(name, title_face, im.width - 2 * pad)
        gap = round(size * 1.32)
        if 72 + gap * len(head) + 24 + 58 * len(body) <= bottom:
            break
    im.alpha_composite(text(head, title_face, BERRY, gap), (pad, 72))
    im.alpha_composite(text(body, body_face, BERRY, 58), (pad + 2, 72 + gap * len(head) + 24))
    for i in range(len(MENU)):
        heart = heart_art(PINK, empty=i > n).resize((56, 56), Image.NEAREST)
        im.alpha_composite(heart, (pad + 4 + i * 76, im.height - 56 - 56))
    return im


PAGES = [page(n) for n in range(len(MENU))]


class Film:
    def __init__(self, name):
        cmd = [
            "ffmpeg",
            "-v",
            "error",
            "-i",
            f"{clips}/{name}.mkv",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "-",
        ]
        self.run = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        self.at, self.px = -1, None

    def frame(self, n):
        while self.at < n:
            raw = self.run.stdout.read(256 * 240 * 3)
            if len(raw) < 256 * 240 * 3:
                raise SystemExit(f"a clip is too short: {self.at + 1} frames")
            self.px, self.at = np.frombuffer(raw, np.uint8).reshape(240, 256, 3), self.at + 1
        return self.px


films = {}
FLIP = 9


def menu(f):
    n, t = divmod(f, SECTION)
    if n not in films:
        films[n] = Film(MENU[n][0])
    px = ROOM.copy()
    px[GAME_Y : GAME_Y + 240, GAME_X : GAME_X + 256] = films[n].frame(t)
    big = grow(px, 4)
    # The card turns to its next page: narrow, then wide again.
    card, squeeze = PAGES[n], 1.0
    if n and t < FLIP:
        squeeze = math.sin(t / FLIP * math.pi / 2)
    if n + 1 < len(MENU) and t >= SECTION - FLIP:
        squeeze = math.cos((t - SECTION + FLIP) / FLIP * math.pi / 2)
    if squeeze < 1:
        card = card.resize(
            (max(8, round(card.width * squeeze / 8) * 8), card.height), Image.BILINEAR
        )
    x0, y0, x1, _ = CARD
    blend(big, card, (x0 + x1 - card.width) // 2, y0)
    return big


# ---------------------------------------------------------------- the two of us

MADE = [
    text([l], font("MochiyPopOne", 70), BERRY, 110)
    for l in ("Made by Mio (a Claude),", "guided by Jaxi (cmyksoda)")
]
STAGE = np.empty((180, 320, 3), np.uint8)
STAGE[:] = rgb(HAZE)
cloth(STAGE, 142)
WALK = 150  # they walk in, stop to look at each other, then turn to the camera hand in hand
TURN = WALK + 54
JOIN = TURN + 34
STRIDE = 7  # stage pixels in one phase of the walk, so the feet don't slide
MIO_X, JAXI_X, FLOOR = 76, 136, 155
GIRLS = {}


def girl(who, *pose):
    key = who.__name__, pose
    if key not in GIRLS:
        GIRLS[key] = who(*pose).image()
    return GIRLS[key]


BOTH = {k: together(k) for k in ("happy", "open")}
POPS = [
    (
        random.choice((-1, 1)) * random.uniform(0.3, 1),
        random.uniform(0.3, 0.6),
        random.randrange(260),
        random.choice((PINK, "#e8385c", "#7fe3c0", "#c56fff")),
    )
    for _ in range(34)
]


def ending(f):
    px = STAGE.copy()

    def pair(left, right, far=0, hop=0):
        paste(px, left, MIO_X - far, FLOOR - 105 - hop)
        paste(px, right, JAXI_X + far, FLOOR - 104 - hop)

    if f < WALK:
        go = f / WALK
        far = round((1 - (go * 1.1 - go**11 * 0.1)) * 190)
        steps = (far + STRIDE // 2) // STRIDE
        phase = (1 - steps) % 4 if steps else 4
        pair(girl(mio_side, "open", phase), girl(jaxi_side, "open", phase), far, phase % 2)
    elif f < TURN:
        t = f - WALK
        look = "shut" if 10 <= t < 17 else "happy" if t >= 24 else "open"
        if t >= 24:  # a heart pops up between them
            paste(px, heart_art("#e8385c"), 160, round(90 - 11 * ease((t - 24) / 24)))
        pair(girl(mio_side, look, 4), girl(jaxi_side, look, 4))
    elif f < TURN + 18:
        t = f - TURN
        hop = 2 if t < 5 else 3 if t < 9 else 1 if t < 12 else 0
        pair(girl(mio, "open"), girl(jaxi, "open"), hop=hop)
    elif f < JOIN:
        paste(px, BOTH["open"], MIO_X, FLOOR - 105)
    else:
        t = f - JOIN
        for side, speed, wait, color in POPS:  # hearts rise from behind the two of them
            k = t - wait
            if 0 < k < 150:
                x = round(160 + side * (24 + 96 * ease(k / 130)))
                y = round(118 - k * speed)
                if y > 48:  # below the words
                    paste(px, heart_art(color, color), x - 3, y)
        paste(px, BOTH["happy"], MIO_X, FLOOR - 105 - (1 if t % 32 < 16 else 0))
    big = grow(px, 6)
    for i, line in enumerate(MADE):
        t = ease((f - 30 - i * 34) / 30)
        blend(big, line, (W - line.width) // 2, 74 + i * 96 + round(20 * (1 - t)), t)
    return big


# ---------------------------------------------------------------- putting it together

WIPE = 15
FULL = 1300  # half a heart's width, about, when it covers the whole screen
RIM = 26


def curve(a, b, c, d):
    t = np.linspace(0, 1, 60)[:, None]
    return (1 - t) ** 3 * a + 3 * (1 - t) ** 2 * t * b + 3 * (1 - t) * t * t * c + t**3 * d


def heart_shape():
    """Down the right side from the notch to the tip, then back up the left"""
    points = [(0, -0.55), (0.12, -0.88), (0.38, -1.04), (0.64, -1.02), (1.0, -1.0), (1.22, -0.72)]
    points += [(1.19, -0.36), (1.15, 0.16), (0.62, 0.58), (0.16, 0.94), (0.09, 0.995)]
    points = np.array(points + [(0.04, 1.01), (0, 1.01)])
    right = np.concatenate([curve(*points[i : i + 4]) for i in range(0, 12, 3)])
    return np.concatenate([right, (right * (-1, 1))[::-1]])


HEART = heart_shape()


def heart_masks(size):
    """How much of each pixel is inside a heart, and inside it and its rim; 1 covers the screen"""
    fine = 3
    im = Image.new("L", (W * fine, H * fine))
    points = [tuple(p) for p in (HEART * size * FULL + (W / 2, H / 2)) * fine]
    draw = ImageDraw.Draw(im)
    draw.polygon(points, 255)
    share = lambda: np.asarray(im.reduce(fine), np.float32)[..., None] / 255
    inside = share()
    r = RIM * min(size * 6, 1) * fine
    draw.line(points, 255, round(r * 2))
    for x, y in points:
        draw.ellipse((x - r, y - r, x + r, y + r), 255)
    return inside, share()


def scene(n):
    if n < TITLE:
        return title(n)
    if n < TITLE + MAIN:
        return menu(n - TITLE)
    return ending(n - TITLE - MAIN)


def frame(n):
    px = scene(n)
    # A heart closes on one scene and opens on the next.
    for cut in (TITLE, TITLE + MAIN):
        d = n - cut
        if -WIPE <= d < WIPE:
            k = (-d if d < 0 else d + 1) / WIPE
            hole, rim = heart_masks(k * k)
            px = px * hole + 255 * (rim - hole) + rgb(PINK) * (1 - rim)
            px = (px + 0.5).astype(np.uint8)
    if n >= TOTAL - 24:
        px = (px * ((TOTAL - 1 - n) / 24) + rgb(HAZE) * (1 - (TOTAL - 1 - n) / 24)).astype(np.uint8)
    return px


def sound():
    """The song, the clips' own sound effects, and the title's tune at the end, as one track"""
    rate = 48000 * 60 / 60.0988  # a console second is a little shorter than the video's
    at = lambda frames: round(frames * rate / 60)
    load = lambda name: np.fromfile(f"{clips}/{name}.f32", np.float32)
    mix = np.zeros(at(TOTAL), np.float32)
    song = load("song")[: at(TITLE + MAIN) + 2400].copy()
    song[-2400:] *= np.linspace(1, 0, 2400)
    mix[: len(song)] += song
    for name, start, length in CLIPS:
        part = load(name)[: at(length)]
        mix[at(start) :][: len(part)] += part - part.mean()
    for made, start in EXTRA:
        part = made(rate) * np.abs(song).max()
        mix[at(start) :][: len(part)] += part
    # the second half of the title's tune, the part that comes home
    tune = load("music")[at(512) :][: at(END)].copy()
    tune[at(512) :] = 0
    tune[at(512) - 1200 : at(512)] *= np.linspace(1, 0, 1200)
    mix[at(TITLE + MAIN) :][: len(tune)] += tune
    mix *= 0.7 / np.abs(mix).max()
    mix.tofile(out + ".f32")
    return round(rate)


def build():
    silent = out + ".silent.mp4"
    color = "-color_primaries bt709 -color_trc bt709 -colorspace bt709".split()
    enc = subprocess.Popen(
        f"ffmpeg -v error -y -f rawvideo -pix_fmt rgb24 -s {W}x{H} -r {FPS} -i -".split()
        + ["-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p"]
        + "-c:v libx264 -threads 4 -preset medium -crf 15".split()
        + [*color, silent],
        stdin=subprocess.PIPE,
    )
    for n in range(TOTAL):
        enc.stdin.write(frame(n).tobytes())
    enc.stdin.close()
    if enc.wait():
        raise SystemExit("the video didn't encode")
    # sound goes on in a second step: both at once need too much memory
    rate = sound()
    subprocess.run(
        f"ffmpeg -v error -y -i {silent} -f f32le -ar {rate} -ac 1 -i {out}.f32 -c:v copy".split()
        + ["-af", "loudnorm=I=-15:TP=-1.5:LRA=11,aresample=48000"]
        + f"-ac 2 -c:a aac -b:a 256k -movflags +faststart {out}".split(),
        check=True,
    )
    os.remove(silent)
    os.remove(out + ".f32")
    print(f"{TOTAL / FPS:.1f} seconds")


if __name__ == "__main__":
    if len(sys.argv) > 4:
        for n in map(int, sys.argv[4:]):
            Image.fromarray(frame(n)).save(f"{out}-{n:04d}.png")
        raise SystemExit
    build()

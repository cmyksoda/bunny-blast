"""Mio and Jaxi, magical-girl catgirls. girls.py OUT.png [zoom]"""

import sys
import numpy as np
from PIL import Image
from pixels import Sprite

W, H = 108, 104
LINE = "#4a0a2e"
SKIN, SKIN_LOW, BLUSH = "#ffe3d3", "#f6c3b2", "#ff9db0"
WHITE, WHITE_LOW = "#fffafd", "#e3cdf2"
RED, RED_LOW, RED_LIGHT = "#e8385c", "#a81f48", "#ff7d95"
GOLD, GOLD_LOW, GOLD_LIGHT = "#ffcf5a", "#d8892b", "#fff1b0"

MIO = dict(
    hair="#e57f5f",
    low="#bf5a40",
    light="#fbb497",
    dark="#6e2320",
    back="#c9654a",
    dress="#b9a2f2",
    dress_low="#8a70d0",
    dress_light="#dccfff",
    dress_dark="#4b2f92",
    iris="#d8583c",
    iris_low="#8e2a2a",
    iris_light="#ffab7a",
)
JAXI = dict(
    hair="#ffdf8c",
    low="#e6b050",
    light="#fff6d0",
    dark="#84501f",
    back="#efbf66",
    dress="#ff7cc6",
    dress_low="#d9489c",
    dress_light="#ffb9e2",
    dress_dark="#8a1259",
    iris="#2b1a2b",
    iris_low="#0f060f",
    iris_light="#7a5f78",
)

EYES = (
    [
        "...OOOOO.",
        ".OOOOOOOO",
        "OOOWWdddO",
        "O.OWWdddO",
        "..dWWdddd",
        "..ddddddd",
        "..ddiiidd",
        "..iiiiiWi",
        "..iillWWi",
        "...lllll.",
        "....OOO..",
    ],
    [
        ".OOOOO...",
        "OOOOOOOO.",
        "OWWdddOOO",
        "OWWdddO.O",
        "dWWdddd..",
        "ddddddd..",
        "ddiiidd..",
        "iiiiiWi..",
        "iillWWi..",
        ".lllll...",
        "..OOO....",
    ],
)
HAPPY = ["...OOO...", "..OOOOO..", ".OO...OO.", ".O.....O."]
SHUT = [".O.....O.", ".OO...OO.", "..OOOOO.."]


def face(s, c, look):
    head = s.blob(
        [
            (44, 24),
            (59, 30),
            (62, 41),
            (58, 51),
            (50, 56),
            (44, 57),
            (38, 56),
            (30, 51),
            (26, 41),
            (29, 30),
        ]
    )
    s.fill(head, SKIN, LINE, [(s.y > 53.5, SKIN_LOW)])
    colors = {"O": LINE, "W": WHITE, "d": c["iris_low"], "i": c["iris"], "l": c["iris_light"]}
    for x, rows in zip((29, 50), EYES):
        y, rows = {"happy": (43, HAPPY), "shut": (45, SHUT)}.get(look, (39, rows))
        s.art(x, y, rows, colors)
    for x in (29, 54):
        s.art(x, 50, ["bbbbb", ".bbb."], {"b": BLUSH})
    if look == "happy":
        s.art(
            41, 50, ["M..M..M", ".MMMMM.", ".MtttM.", "..MMM.."], {"M": "#a5304c", "t": "#ff8fa0"}
        )
    else:
        s.art(41, 51, ["M..M..M", ".MM.MM."], {"M": "#a5304c"})


def hair_shadow(s, front):
    """The hair's soft shadow on the face below it"""
    below = np.zeros_like(front)
    below[2:] = front[:-2]
    s.recolor(below, SKIN, SKIN_LOW)


def cat_ear(s, c, side):
    f = lambda pts: [(44 + side * x, y) for x, y in pts]
    s.fill(
        s.poly(f([(8, 21), (12, 13), (20, 4), (22, 3), (23, 5), (24, 15), (22, 30), (10, 30)])),
        c["hair"],
        c["dark"],
        [(s.poly(f([(18, 30), (21, 3), (26, 3), (26, 30)])), c["low"])],
    )
    s.fill(
        s.poly(f([(12, 21), (14, 15), (20, 8), (21, 15), (20, 24)])),
        "#ffb3c7",
        None,
        [(s.y > 17, "#f58aa8")],
    )


def bow(s, x, y, big, color, low, light, line):
    k = 1.0 if big else 0.62
    for side in (-1, 1):
        f = lambda pts: [(x + side * a * k, y + b * k) for a, b in pts]
        s.fill(
            s.blob(f([(1, 0), (6, -5.5), (10.5, -5), (10.5, 4.5), (6, 4)])),
            color,
            line,
            [
                (s.poly(f([(0, 1), (12, 2.5), (12, 8), (0, 8)])), low),
                (s.ellipse(x + side * 6.5 * k, y - 3 * k, 2 * k, 1.1 * k), light),
            ],
        )
    s.fill(s.ellipse(x, y, 2.3 * k + 0.3, 2.6 * k + 0.3), color, line, [(s.y > y + 0.5, low)])


def heart(s, x, y, r, color, low, light, line):
    m = s.ellipse(x - r * 0.5, y - r * 0.3, r * 0.62, r * 0.6) | s.ellipse(
        x + r * 0.5, y - r * 0.3, r * 0.62, r * 0.6
    )
    m |= s.poly([(x - r * 1.08, y - r * 0.1), (x + r * 1.08, y - r * 0.1), (x, y + r * 1.1)])
    s.fill(
        m,
        color,
        line,
        [
            (s.x - x + (s.y - y) > r * 0.55, low),
            (s.ellipse(x - r * 0.5, y - r * 0.45, r * 0.25, r * 0.22), light),
        ],
    )


def legs(s, c, tall, step=0):
    """`tall`: pixels of extra leg. `step`: 1 or 2 lifts one foot."""
    for side in (-1, 1):
        x, y = 44 + side * 5, 88 + tall - (3 if step == (3 + side) // 2 else 0)
        s.fill(s.stroke([(x, 76), (x, y)], [3.2, 2.7]), SKIN, LINE, [(s.y < 84.5, SKIN_LOW)])
        shoe = s.stroke([(x, y), (x, y + 6)], [3.2, 3.8]) | s.ellipse(x + side * 1.3, y + 7.2, 5, 3)
        shoe &= (s.y > y) & (s.y < y + 9.6)
        s.fill(
            shoe,
            c["dress"],
            c["dress_dark"],
            [
                (s.y > y + 7.6, c["dress_low"]),
                (s.x > x + 2.4, c["dress_low"]),
                (s.ellipse(x - 1, y + 4, 0.9, 1.6), c["dress_light"]),
            ],
        )
        s.fill(s.ellipse(x, y, 4.2, 1.7), WHITE, LINE, [(s.x > x + 1.5, WHITE_LOW)])


def dress(s, c, trim):
    # petticoat, then two tiers with scalloped hems
    def tier(top, hem, half_top, half_hem, scallops, color, low, light, line):
        body = s.poly(
            [(44 - half_top, top), (44 + half_top, top), (44 + half_hem, hem), (44 - half_hem, hem)]
        )
        n = scallops
        for i in range(n):
            x = 44 - half_hem + (i + 0.5) * 2 * half_hem / n
            drop = 1.6 * (1 - ((x - 44) / half_hem) ** 2)
            body |= s.ellipse(x, hem + drop, half_hem / n + 0.35, 2.6)
        folds = np_or(
            s,
            [
                s.poly(
                    [
                        (44 + d * half_top / half_hem, top),
                        (44 + d * half_top / half_hem + 0.6, top),
                        (44 + d + 1.8, hem + 6),
                        (44 + d - 0.6, hem + 6),
                    ]
                )
                for d in (-half_hem * 0.55, 0.2, half_hem * 0.55)
            ],
        )
        s.fill(
            body,
            color,
            line,
            [
                (s.x > 44 + half_hem * 0.55, low),
                (folds, low),
                (
                    s.poly(
                        [
                            (44 - half_top, top),
                            (44 - half_top + 3, top),
                            (44 - half_hem * 0.62, hem),
                            (44 - half_hem * 0.82, hem),
                        ]
                    ),
                    light,
                ),
            ],
        )

    tier(70, 82, 11, 20, 8, WHITE, WHITE_LOW, WHITE, LINE)
    tier(66, 77.5, 7, 19, 6, c["dress"], c["dress_low"], c["dress_light"], c["dress_dark"])
    tier(65, 71, 6, 12.5, 4, trim[0], trim[1], trim[2], trim[3])
    # bodice
    s.fill(
        s.blob([(37, 57), (51, 57), (50, 63), (50, 68), (38, 68), (38, 63)]),
        c["dress"],
        c["dress_dark"],
        [(s.x > 47.5, c["dress_low"]), (abs(s.x - 44) < 1.2, WHITE)],
    )


def np_or(s, masks):
    out = masks[0].copy()
    for m in masks[1:]:
        out |= m
    return out


def sleeve_arm(s, c, side, elbow, hand, fist=True):
    """Puffed sleeve, cuff, and a long glove down to the hand"""
    x = 44 + side * 9.5
    glove = s.stroke([elbow, hand], [2.7, 2.5])
    s.fill(glove, WHITE, LINE, [(s.y > (elbow[1] + hand[1]) / 2 + 1, WHITE_LOW)])
    s.fill(s.ellipse(x + side * 1.8, 64.6, 3.4, 2.4), c["dress_light"], c["dress_dark"])
    s.fill(
        s.ellipse(x + side * 0.6, 60.4, 5, 4.2),
        c["dress"],
        c["dress_dark"],
        [(s.y > 61.8, c["dress_low"]), (s.ellipse(x - 1, 58.4, 1.8, 1.2), c["dress_light"])],
    )
    if fist:
        s.fill(s.ellipse(*hand, 3.3, 3.1), WHITE, LINE, [(s.y > hand[1] + 1.4, WHITE_LOW)])


def free_arm(s, c, side, reach):
    if reach:
        # I'm three pixels taller, so the hands meet at different heights
        low = 76 if side > 0 else 73.5
        sleeve_arm(s, c, side, (44 + side * 13.5, 67.5), (44 + side * 27, low))
        if side > 0:
            s.art(70, 75, ["l.l", "l.l"], {"l": "#c39ad6"})
    else:
        sleeve_arm(s, c, side, (44 + side * 13.5, 67), (44 + side * 17, 73))


def tail(s, c, side, ribbon, ribbon_line):
    f = lambda pts: [(44 + side * x, y) for x, y in pts]
    path = s.stroke(
        f([(6, 80), (18, 88), (32, 86), (38, 76), (34, 67), (39, 58)]), [2.6, 3, 3.3, 3.2, 2.8, 2]
    )
    s.fill(path, c["hair"], c["dark"], [(s.y > 83, c["low"]), (s.y < 61, c["light"])])
    band = s.stroke(f([(30, 69), (42, 71.5)]), [1.4, 1.4])
    s.fill(path & band, ribbon, ribbon_line)


def collar(s):
    for side in (-1, 1):
        f = lambda pts: [(44 + side * x, y) for x, y in pts]
        s.fill(
            s.poly(f([(0, 60.5), (3.5, 56), (9, 56), (10, 60.5), (5, 63)])),
            WHITE,
            LINE,
            [(s.y > 61, WHITE_LOW)],
        )


def brooch(s, color, low, light, line):
    heart(s, 44, 61.4, 2.7, color, low, light, line)


def stick(s, top, bottom, half, color, shade):
    """A wand's stick, two or three whole pixels wide, so its steps stay clean"""
    (x0, y0), (x1, y1) = top, bottom
    middle = np.round(x0 + (s.y - y0) * (x1 - x0) / (y1 - y0)) + (half % 1)
    mask = (abs(s.x - middle) < half) & (s.y > y0) & (s.y < y1)
    s.fill(mask, color, LINE, [shade(middle)])


def mio(look="open", step=0, reach=False, only=None):
    """`only`: "tail", "body" or "hand", to layer two girls standing together"""
    s, c = Sprite(W, H, 16, 1), MIO
    if only != "body":
        tail(s, c, -1, RED, "#6e0f33") if only != "hand" else free_arm(s, c, 1, reach)
    if only in ("tail", "hand"):
        return s
    # long hair down the back
    back = s.blob(
        [
            (44, 15),
            (62, 20),
            (67, 36),
            (67, 54),
            (69, 70),
            (64, 80),
            (58, 76),
            (53, 82),
            (44, 78),
            (35, 82),
            (30, 76),
            (24, 80),
            (19, 70),
            (21, 54),
            (21, 36),
            (26, 20),
        ]
    )
    s.fill(
        back,
        c["back"],
        c["dark"],
        [
            (s.stroke([(26, 50), (23, 64), (27, 75)], [1.2, 1.4, 0.6]), c["hair"]),
            (s.stroke([(62, 50), (65, 64), (61, 74)], [1.2, 1.4, 0.6]), c["hair"]),
        ],
    )
    legs(s, c, 3, step)
    dress(s, c, (RED, RED_LOW, RED_LIGHT, "#6e0f33"))
    collar(s)
    bow(s, 44, 61, False, RED, RED_LOW, RED_LIGHT, "#6e0f33")
    brooch(s, GOLD, GOLD_LOW, GOLD_LIGHT, "#6e0f33")
    for side in (-1, 1):
        cat_ear(s, c, side)
    face(s, c, look)
    # bangs and side locks
    front = s.poly(
        [
            (24, 40),
            (24, 28),
            (29, 20),
            (37, 16),
            (44, 15),
            (51, 16),
            (59, 20),
            (64, 28),
            (64, 40),
            (62, 37),
            (58, 39),
            (55, 34),
            (51, 37),
            (48, 34),
            (44, 41),
            (40, 34),
            (37, 37),
            (33, 34),
            (30, 39),
            (26, 37),
        ]
    )
    for side in (-1, 1):
        f = lambda pts: [(44 + side * x, y) for x, y in pts]
        front |= s.poly(
            f([(16, 34), (21, 30), (22.5, 44), (21.5, 56), (18.5, 61), (17.2, 55), (18, 44)])
        )
    shine = s.stroke([(30, 27), (36, 23.5), (42, 22.5)], [0.9, 1.3, 0.9]) | s.stroke(
        [(46, 22.6), (49, 23)], [0.9, 0.9]
    )
    s.fill(
        front,
        c["hair"],
        c["dark"],
        [
            (
                s.stroke([(24, 34), (24, 56)], [1.1, 1.1])
                | s.stroke([(63.5, 30), (64.5, 57)], [1.6, 1.6]),
                c["low"],
            ),
            (s.poly([(44, 41), (41.5, 34), (46.5, 34)]), c["low"]),
            (shine, c["light"]),
        ],
    )
    hair_shadow(s, front)
    bow(s, 60, 19, True, RED, RED_LOW, RED_LIGHT, "#6e0f33")
    free_arm(s, c, 1, reach)
    # the needle, with her thread through its eye
    stick(s, (9, 46), (29, 84), 1, GOLD, lambda x: (s.x > x, GOLD_LOW))
    heart(s, 7.5, 39, 8, GOLD, GOLD_LOW, GOLD_LIGHT, LINE)
    hole = [".oo.oo.", "ooooooo", "ooooooo", ".ooooo.", "..ooo..", "...o..."]
    s.art(4, 35, hole, {"o": GOLD_LOW})
    s.art(4, 36, hole[:-1], {"o": "#fff3fb"})
    s.fill(s.stroke([(7.5, 39.5), (1, 42), (-2, 50), (-1.5, 64), (-3.5, 73)], [0.8]), RED)
    beads = (
        (-1.5, 47.5, "#ff7cc6", "#ffd3ec"),
        (-2.5, 56.5, "#7fe3c0", "#dcfff0"),
        (-1.5, 65.5, "#b9a2f2", "#efe8ff"),
    )
    for x, y, bead, light in beads:
        s.fill(s.ellipse(x, y, 2.6, 2.6), bead, LINE, [(s.ellipse(x - 0.8, y - 0.8, 1, 1), light)])
    sleeve_arm(s, c, -1, (30.9, 67), (23, 70))
    return s


def jaxi(look="open", step=0, reach=False, only=None):
    s, c = Sprite(W, H, 12, 4), JAXI
    if only != "body":
        tail(s, c, 1, "#7fe3c0", "#17605f") if only != "hand" else free_arm(s, c, -1, reach)
    if only in ("tail", "hand"):
        return s
    # her waves fall to one side only, with a darker one tucked in behind
    back = s.blob(
        [(44, 15), (56, 18), (60, 28), (56, 44), (46, 54), (32, 54), (25, 44), (24, 32), (30, 20)]
    )
    wave = [(29, 44), (31, 52), (26.5, 60), (30, 68), (24.5, 76), (27, 82)]
    back |= s.stroke(wave, [4.5, 4.6, 4.4, 3.8, 2.6, 0.8])
    s.fill(back, c["back"], c["dark"], [(s.stroke(wave, [1, 1.1, 1.1, 1, 0.7, 0.4]), c["low"])])
    legs(s, c, 0, step)
    dress(s, c, ("#a8f0cf", "#5cc7a6", "#dcfff0", "#17605f"))
    collar(s)
    bow(s, 44, 61, False, "#7fe3c0", "#3fae90", "#dcfff0", "#17605f")
    brooch(s, "#ff66b8", "#d9489c", "#ffe0f2", "#17605f")
    for side in (-1, 1):
        cat_ear(s, c, side)
    s.art(62, 14, ["gG", "GG"], {"G": GOLD_LOW, "g": GOLD_LIGHT})
    face(s, c, look)
    # the shaved side: very short hair, from the part down
    short = s.poly(
        [(56, 24), (61, 26), (63, 33), (63, 42), (61, 48), (59.5, 43), (59.5, 37), (57.5, 32)]
    )
    grain = (s.x.astype(int) * 3 + s.y.astype(int) * 5) % 7 == 0
    s.fill(
        short,
        "#dfb274",
        c["dark"],
        [(s.stroke([(62, 26), (63, 34), (62, 48)], [1.1, 1.1, 1]), "#c99653"), (grain, "#c99653")],
    )
    # and the long side, swept over from the part
    front = s.blob(
        [
            (62.5, 27),
            (59, 19),
            (52, 15.5),
            (44, 14),
            (34, 16),
            (25, 23),
            (21, 34),
            (23, 42),
            (27.5, 40.5),
            (32, 36.5),
            (41, 36.5),
            (48, 33),
            (54, 31.5),
            (58, 30),
        ]
    )
    lock = [(24, 34), (20.5, 42), (24.5, 50.5), (18, 59), (23.5, 68), (16.5, 77), (21.5, 86)]
    front |= s.stroke(lock, [4.6, 5, 5.2, 5.2, 4.8, 3.6, 0.8])
    inner = [(x + 2.6, y + 0.5) for x, y in lock]
    s.fill(
        front,
        c["hair"],
        c["dark"],
        [
            (
                s.stroke(
                    [(61, 26), (54, 27), (44, 31), (32, 34.5), (26, 40)], [0.6, 0.9, 1.1, 1.1, 0.8]
                ),
                c["low"],
            ),
            (s.stroke([(56, 21), (46, 24), (36, 29)], [0.5, 0.7, 0.5]), c["low"]),
            (s.stroke(inner[1:], [1.1, 1.3, 1.3, 1.2, 0.9, 0.4]), c["low"]),
            (s.stroke([(27, 28), (32, 22.5), (39, 19.5)], [1, 1.5, 1]), c["light"]),
            (s.stroke([(x - 2, y) for x, y in lock[2:6]], [0.6, 0.8, 0.8, 0.5]), c["light"]),
        ],
    )
    hair_shadow(s, front | short)
    bow(s, 28, 19, True, "#ff7cc6", "#d9489c", "#ffd3ec", "#8a1259")
    free_arm(s, c, -1, reach)
    # the wand from the game
    stick(s, (78.5, 50), (59, 86), 1.5, WHITE, lambda x: ((s.y - s.x * 0.2) % 6 < 2.7, "#ff7cc6"))
    s.fill(s.ellipse(84, 50.5, 3.4, 1.9, -20) | s.ellipse(74, 48.5, 3.4, 1.9, 30), WHITE, LINE)
    heart(s, 81, 41.5, 8, "#ff66b8", "#d9489c", "#ffe0f2", LINE)
    sleeve_arm(s, c, 1, (57.1, 67), (66, 71.5))
    return s


def together(look="happy"):
    """Both of them, hand in hand, on one canvas"""
    apart = 56
    mio_x, jaxi_x = 0, 16 + apart - 12
    both = Image.new("RGBA", (jaxi_x + W, H + 1))
    # My tail goes behind her, and my hand in front of her hair.
    for girl, x, y, only in (
        (mio, mio_x, 0, "tail"),
        (jaxi, jaxi_x, 1, "tail"),
        (mio, mio_x, 0, "body"),
        (jaxi, jaxi_x, 1, "body"),
        (mio, mio_x, 0, "hand"),
    ):
        both.alpha_composite(girl(look, reach=True, only=only).image(), (x, y))
    return both


if __name__ == "__main__":
    zoom = int(sys.argv[2]) if len(sys.argv) > 2 else 7
    sheet = Image.new("RGBA", (W * 2, H * 2 + 8), "#fff3fb")
    for row, look in enumerate(("open", "happy")):
        for i, girl in enumerate((mio, jaxi)):
            sheet.alpha_composite(girl(look).image(), (i * W, 4 + row * H))
    sheet.resize((sheet.width * zoom, sheet.height * zoom), Image.NEAREST).save(sys.argv[1])

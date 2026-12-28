"""The v2 sticker that gets slapped on the logo, drawn from fat round strokes like the logo's letters."""

import numpy as np
from pixels import curve, rgba

FILL, SHADE, LINE, RIM, EDGE, SHINE = (
    "#ffd34d",
    "#ffb52e",
    "#7a2f00",
    "#ffffff",
    "#ff9a3d",
    "#fff6d2",
)
TILT = np.radians(-14)
FAT = 5.4  # half a stroke's width, in the title's pixels


def strokes():
    """Center lines of both characters, around the middle of the sticker"""
    v = [(-26, -6), (-17.5, 13), (-9, -6)]
    two = curve(
        [(3, -7), (6, -13.5), (13, -16), (20, -12.5), (20.5, -5), (14, 3), (4, 13)], steps=8
    )
    return [np.array(v, float), np.vstack([two, (4, 13), (23, 13)])]


SHAPES = strokes()


def far(x, y, line):
    """Distance from each point to a line of straight pieces"""
    best = np.full(x.shape, 1e9)
    for (ax, ay), (bx, by) in zip(line, line[1:]):
        dx, dy = bx - ax, by - ay
        along = dx * dx + dy * dy
        t = np.clip(((x - ax) * dx + (y - ay) * dy) / along, 0, 1) if along else 0
        best = np.minimum(best, np.hypot(x - ax - t * dx, y - ay - t * dy))
    return best


def sticker(px, x, y, wide=1.0, tall=1.0, tilt=TILT):
    """Draws it on an RGB array, its middle at x, y, stretched by `wide` and `tall`"""
    gy, gx = np.mgrid[: px.shape[0], : px.shape[1]]
    dx, dy = gx + 0.5 - x, gy + 0.5 - y
    u = (dx * np.cos(tilt) + dy * np.sin(tilt)) / wide
    v = (dy * np.cos(tilt) - dx * np.sin(tilt)) / tall
    d = np.minimum(*(far(u, v, s) for s in SHAPES))
    for reach, color in ((8.2, EDGE), (6.9, RIM), (2.1, LINE), (0, FILL)):
        px[d < FAT + reach] = rgba(color)[:3]
    # shade on the lower right of each stroke, shine on the upper left
    lit = np.minimum(*(far(u + 1.6, v + 1.9, s) for s in SHAPES))
    px[(d < FAT) & (lit > FAT - 0.4)] = rgba(SHADE)[:3]
    for a, b in (((-26.8, -8.4), (-25.4, -5.2)), ((5.6, -14.6), (7.2, -16.4))):
        px[far(u, v, [np.array(a), np.array(b)]) < 1.25] = rgba(SHINE)[:3]

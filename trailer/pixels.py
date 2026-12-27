"""Pixel art out of shapes: masks from curves, painted in layers with colored outlines."""

import numpy as np
from PIL import Image


class Sprite:
    def __init__(self, w, h, ox=0, oy=0):
        """ox, oy: where the drawing's own 0, 0 lies on the canvas"""
        self.w, self.h, self.ox, self.oy = w, h, ox, oy
        self.px = np.zeros((h, w, 4), np.uint8)
        self.y, self.x = np.mgrid[0:h, 0:w] + 0.5
        self.x -= ox
        self.y -= oy

    def ellipse(self, cx, cy, rx, ry, turn=0.0):
        a = np.radians(turn)
        dx, dy = self.x - cx, self.y - cy
        u, v = dx * np.cos(a) + dy * np.sin(a), dy * np.cos(a) - dx * np.sin(a)
        return (u / rx) ** 2 + (v / ry) ** 2 <= 1

    def poly(self, pts):
        inside = np.zeros((self.h, self.w), bool)
        for (x0, y0), (x1, y1) in zip(pts, pts[1:] + pts[:1]):
            if y0 != y1:
                across = (y0 > self.y) != (y1 > self.y)
                inside ^= across & (self.x < (x1 - x0) * (self.y - y0) / (y1 - y0) + x0)
        return inside

    def blob(self, pts):
        """A smooth closed shape through the points"""
        return self.poly(curve(pts, closed=True))

    def stroke(self, pts, widths):
        """A smooth line through the points, `widths` (radii) spread along it"""
        path = curve(pts)
        out = np.zeros((self.h, self.w), bool)
        for i, (px, py) in enumerate(path):
            r = np.interp(i / (len(path) - 1), np.linspace(0, 1, len(widths)), widths)
            out |= (self.x - px) ** 2 + (self.y - py) ** 2 <= r * r
        return out

    def stamp(self, x, y, rows):
        """A mask typed in by hand"""
        out = np.zeros((self.h, self.w), bool)
        for j, row in enumerate(rows):
            for i, c in enumerate(row):
                out[self.oy + y + j, self.ox + x + i] = c != "."
        return out

    def art(self, x, y, rows, colors):
        """Pixels typed in by hand; a dot leaves what is there"""
        for j, row in enumerate(rows):
            for i, c in enumerate(row):
                if c != ".":
                    self.px[self.oy + y + j, self.ox + x + i] = rgba(colors[c])

    def fill(self, mask, color, line=None, shade=(), only=None):
        """One layer: its outline, its color, then (mask, color) pairs clipped to it"""
        if line:
            grown = mask.copy()
            grown[1:] |= mask[:-1]
            grown[:-1] |= mask[1:]
            grown[:, 1:] |= mask[:, :-1]
            grown[:, :-1] |= mask[:, 1:]
            ring = grown & ~mask
            if only is not None:
                ring &= only
            self.px[ring] = rgba(line)
        self.px[mask] = rgba(color)
        for part, c in shade:
            self.px[mask & part] = rgba(c)

    def recolor(self, mask, old, new):
        """Changes one color where the mask is"""
        self.px[mask & (self.px == rgba(old)).all(axis=2)] = rgba(new)

    def image(self, zoom=1):
        return Image.fromarray(self.px).resize((self.w * zoom, self.h * zoom), Image.NEAREST)


def curve(pts, closed=False, steps=14):
    """Catmull-Rom through the points"""
    p = [np.array(q, float) for q in pts]
    p = [p[-1], *p, p[0], p[1]] if closed else [p[0], *p, p[-1]]
    out = []
    for a, b, c, d in zip(p, p[1:], p[2:], p[3:]):
        for t in np.arange(steps) / steps:
            out.append(
                0.5
                * (
                    2 * b
                    + (c - a) * t
                    + (2 * a - 5 * b + 4 * c - d) * t**2
                    + (3 * b - a - 3 * c + d) * t**3
                )
            )
    if not closed:
        out.append(p[-1])
    return [tuple(q) for q in out]


def rgba(color):
    return tuple(int(color[i : i + 2], 16) for i in (1, 3, 5)) + (255,)

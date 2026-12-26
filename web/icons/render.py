#!/usr/bin/env python3
"""Draws the site's icons: render.py CHROME. One bunny at several levels of detail, and a pixel one for 16."""

import os, struct, subprocess, sys, tempfile, zlib

here = os.path.dirname(os.path.abspath(__file__))
BERRY, PINK, HAZE, WHITE = "#600135", "#ff66cb", "#ffc3f0", "#ffffff"


def bunny(rim, line, fine):
    """The bunny around 0,0, about 60 units tall. rim: white edge outside the outline; fine: mouth and cheeks."""

    def body(grow, color):
        ears = "".join(
            f'<path d="M{s * 11.5} -17 L{s * 8.5} 6" stroke="{color}"'
            f' stroke-width="{2 * (6.6 + grow)}" stroke-linecap="round"/>'
            for s in (-1, 1)
        )
        return ears + f'<ellipse cx="0" cy="11" rx="{21 + grow}" ry="{16 + grow}" fill="{color}"/>'

    def bow(grow, color):
        loop = lambda s: (
            f"M12.5 -4.5 C{12.5 + s * 5} -13 {12.5 + s * 12} -12 {12.5 + s * 11.5} -4.5 C{12.5 + s * 12} 3 {12.5 + s * 5} 4 12.5 -4.5 Z"
        )
        return (
            "".join(
                f'<path d="{loop(s)}" fill="{color}" stroke="{color}"'
                f' stroke-width="{2 * grow}" stroke-linejoin="round"/>'
                for s in (-1, 1)
            )
            + f'<circle cx="12.5" cy="-4.5" r="{3.4 + grow}" fill="{color}"/>'
        )

    parts = [body(rim + line, WHITE) + bow(rim + line, WHITE)] if rim else []
    parts += [body(line, BERRY), body(0, WHITE)]
    parts += [
        f'<path d="M{s * 11.3} -16 L{s * 9.7} -5" stroke="{PINK}"'
        f' stroke-width="{5.6 if fine else 6}" stroke-linecap="round"/>'
        for s in (-1, 1)
    ]
    parts += [
        bow(line, BERRY),
        bow(0, PINK),
        f'<circle cx="12.5" cy="-4.5" r="{4.6 if fine else 4.2}" fill="{BERRY}"/>'
        f'<circle cx="12.5" cy="-4.5" r="{2.8 if fine else 1.8}" fill="{PINK}"/>',
    ]
    eye = (2.5, 3.7) if fine else (3.1, 4.4)
    parts += [
        f'<ellipse cx="{s * 8.4}" cy="9.5" rx="{eye[0]}" ry="{eye[1]}" fill="{BERRY}"/>'
        for s in (-1, 1)
    ]
    if fine:
        parts += [
            f'<circle cx="{s * 8.4 - 0.7}" cy="7.9" r="1" fill="{WHITE}"/>'
            f'<ellipse cx="{s * 14.6}" cy="16" rx="3.4" ry="2.3" fill="{PINK}"/>'
            for s in (-1, 1)
        ]
        parts.append(
            f'<ellipse cx="0" cy="14.2" rx="2.3" ry="1.6" fill="{PINK}"/>'
            f'<path d="M-4.6 17 Q-2.3 20.4 0 17 Q2.3 20.4 4.6 17" fill="none" stroke="{BERRY}"'
            f' stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>'
        )
    else:
        parts.append(f'<ellipse cx="0" cy="15.6" rx="3" ry="2.2" fill="{PINK}"/>')
    return "".join(parts)


def svg(size, scale, inside, ground=""):
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}">{ground}'
        f'<g transform="translate({size / 2} {size / 2 + 0.4 * scale}) scale({scale})">'
        f'{inside}</g></svg>'
    )


# Scalloped, like the lace in the game
def lace(size, inset, n):
    import math

    r = size / 2 - inset
    dots = "".join(
        f'<circle cx="{size / 2 + r * math.cos(k * math.tau / n):.2f}"'
        f' cy="{size / 2 + r * math.sin(k * math.tau / n):.2f}"'
        f' r="{math.pi * r / n * 1.08:.2f}" fill="{WHITE}"/>'
        for k in range(n)
    )
    return (
        f'<rect width="{size}" height="{size}" fill="{HAZE}"/>{dots}'
        f'<circle cx="{size / 2}" cy="{size / 2}" r="{r:.2f}" fill="{WHITE}"/>'
        f'<circle cx="{size / 2}" cy="{size / 2}" r="{r - size * 0.02:.2f}" fill="{PINK}"/>'
    )


PIXELS = """
..bbb......bbb..
.bwwwb....bwwwb.
.bwpwb....bwpwb.
.bwpwb...bbbbbbb
.bwpwbbbbbppbppb
.bwwwwwwwbpppppb
bwwwwwwwwbppbppb
bwwwwwwwwwbbbbbb
bwwwwwwwwwwwwwwb
bwwbbwwwwwwbbwwb
bwwbbwwwwwwbbwwb
bwwwwwwppwwwwwwb
bppwwwwwwwwwwppb
.bwwwwwwwwwwwwb.
..bbwwwwwwwwbb..
....bbbbbbbb....
""".split()
COLORS = {
    ".": (0, 0, 0, 0),
    "b": (0x60, 0x01, 0x35, 255),
    "w": (255, 255, 255, 255),
    "p": (0xFF, 0x66, 0xCB, 255),
}


def png(rows):
    chunk = lambda kind, d: (
        struct.pack(">I", len(d)) + kind + d + struct.pack(">I", zlib.crc32(kind + d))
    )
    raw = b"".join(b"\0" + b"".join(bytes(COLORS[c]) for c in row) for row in rows)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", len(rows[0]), len(rows), 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def shoot(code, size, name):
    with tempfile.NamedTemporaryFile("w", suffix=".html", delete=False) as f:
        f.write(
            f"<style>*{{margin:0}}svg{{display:block;width:{size}px;height:{size}px}}</style>{code}"
        )
    subprocess.run(
        [
            sys.argv[1],
            "--headless",
            "--no-sandbox",
            "--hide-scrollbars",
            "--default-background-color=00000000",
            f"--window-size={size},{size}",
            f"--screenshot={here}/{name}",
            f"file://{f.name}",
        ],
        check=True,
        stderr=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
    )
    os.remove(f.name)
    return open(f"{here}/{name}", "rb").read()


sticker = svg(64, 0.98, bunny(2.4, 2.2, True))
open(f"{here}/favicon.svg", "w").write(sticker)
small = svg(64, 1.06, bunny(0, 2.9, False))
app, safe = (
    svg(512, 6.1, bunny(0, 2.0, True), lace(512, 44, 20)),
    svg(512, 4.9, bunny(0, 2.0, True), lace(512, 92, 20)),
)
shoot(app, 180, "apple-touch-icon.png")
shoot(app, 192, "icon-192.png")
shoot(app, 512, "icon-512.png")
shoot(safe, 512, "icon-maskable-512.png")
sizes = [(16, png(PIXELS)), (32, shoot(small, 32, "32.png")), (48, shoot(sticker, 48, "48.png"))]
at, head, body = 6 + 16 * len(sizes), struct.pack("<HHH", 0, 1, len(sizes)), b""
for size, data in sizes:
    head += struct.pack("<BBBBHHII", size, size, 0, 0, 1, 32, len(data), at + len(body))
    body += data
open(f"{here}/favicon.ico", "wb").write(head + body)
for name in ("32.png", "48.png"):
    os.remove(f"{here}/{name}")

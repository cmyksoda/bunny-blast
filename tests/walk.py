#!/usr/bin/env python3
"""Walks the player across every edge between two kinds of floor, both ways, and along every slanted
wall, in the running ROM. Shut doors have to open on the way. Fails if a walk gets stuck, or if one
gets up a ledge that is too tall."""

import math, os, re, subprocess, sys
import level

root = level.root
build = os.path.abspath(os.environ.get("OUT") or f"{root}/project-data/build")
sym = {
    m[2]: int(m[1], 16)
    for m in re.finditer(r"al (\w+) \.(\w+)", open(f"{build}/longshot.lbl").read())
}
names = "px py theta hearts over".split()
WAYS = (1, 0, 0), (0, 1, 64), (-1, 0, 128), (0, -1, 192)


def roomy(x, y):
    """The player fits here."""
    return all(
        level.sector(x + a, y + b) not in level.solid for a in (-0.32, 0.32) for b in (-0.32, 0.32)
    )


# Where to stand, the view angle, and how far to get straight ahead
walks = []
for y, row in enumerate(level.rows):
    for x, _ in enumerate(row):
        middle = x + 0.5, y + 0.5
        if (x, y) in level.cuts:
            x0, y0, slope, *_ = level.cuts[x, y]
            ends = [min(max(y0 + (x + e - x0) * slope, y), y + 1) for e in (0, 1)]
            line_y = sum(ends) / 2
            line_x = x0 + (line_y - y0) / slope
            spots = [(line_x - dx / 2, line_y - dy / 2, dx, dy, a) for dx, dy, a in WAYS]
        else:
            spots = [(*middle, dx, dy, a) for dx, dy, a in WAYS]
        for sx, sy, dx, dy, a in spots:
            ex, ey = sx + dx, sy + dy
            if not (0 < ex < 24 and 0 < ey < 24) or level.sector(sx, sy) == level.sector(ex, ey):
                continue
            if roomy(sx, sy) and roomy(ex, ey):
                tall = level.floor(ex, ey) - level.floor(sx, sy) > 24
                walks.append((sx, sy, a, 0.0 if tall else 1.0))
crossings = len(walks)

# Slanted walls, walked into at an angle: the player has to slide along
for (x, y), (x0, y0, slope, above, below) in level.cuts.items():
    if (above in level.solid) == (below in level.solid):
        continue
    side = 1 if above in level.solid else -1
    out = math.atan2(side, -slope * side)
    mx = x + 0.5
    my = y0 + (mx - x0) * slope
    if math.floor(my) != y:
        continue
    for turn in (-0.8, 0.8):
        sx, sy = mx + math.cos(out) * 0.6, my + math.sin(out) * 0.6
        heading = out + math.pi + turn
        along = out + math.pi + math.copysign(math.pi / 2, turn)
        ex, ey = sx + math.cos(along) * 0.6, sy + math.sin(along) * 0.6
        if roomy(sx, sy) and roomy(ex, ey):
            walks.append((sx, sy, round(heading * 256 / math.tau) % 256, 0.4))

lua = "SYM={" + ",".join(f"{n}={sym[n]}" for n in names) + "}\nWALKS={"
lua += ",".join("{%d,%d,%d}" % (round(x * 256), round(y * 256), a) for x, y, a, _ in walks) + "}\n"
lua += """
local mem = emu.memType.nesDebug
local n, walk, waited = 0, 0, 0
local function pos(a) return emu.read(a, mem) + emu.read(a + 1, mem) * 256 end
local function put(a, v) emu.write(a, v & 255, mem) emu.write(a + 1, v >> 8, mem) end
emu.addEventCallback(function()
  emu.setInput({start = n >= 60 and n < 70, up = walk > 0}, 0)
end, emu.eventType.inputPolled)
emu.addEventCallback(function()
  n, waited = n + 1, waited + 1
  if n < 180 then return end
  if WALKS[walk] then
    if waited % 6 == 0 then print(string.format("W %d %d %d", walk, pos(SYM.px), pos(SYM.py))) end
    if waited < 180 then return end
  end
  walk, waited = walk + 1, 0
  local w = WALKS[walk]
  if not w then emu.stop(0) return end
  put(SYM.px, w[1]) put(SYM.py, w[2])
  emu.write(SYM.theta, w[3], mem) emu.write(SYM.hearts, 99, mem) emu.write(SYM.over, 0, mem)
end, emu.eventType.endFrame)
"""
open(f"{build}/walk.lua", "w").write(lua)
mesen = f"{root}/project-data/tools/mesen/Mesen"
out = subprocess.run(
    [mesen, "--testrunner", "--timeout=900", f"{build}/longshot.nes", f"{build}/walk.lua"],
    stdout=subprocess.PIPE,
    text=True,
).stdout
path = {}
for m in re.finditer(r"W (\d+) (\d+) (\d+)", out):
    path.setdefault(int(m[1]) - 1, []).append((int(m[2]) / 256, int(m[3]) / 256))
bad = 0
for i, (x, y, angle, far) in enumerate(walks):
    steps = path.get(i, [(x, y)])
    if i < crossings:
        a = angle * math.tau / 256
        got = max((px - x) * math.cos(a) + (py - y) * math.sin(a) for px, py in steps)
    else:
        got = max(math.hypot(px - x, py - y) for px, py in steps)
    inside = [p for p in steps if level.sector(*p) in level.solid]
    if got < far - 0.01 or inside or far == 0 and got > 0.5:
        bad += 1
        kind = "crossing" if i < crossings else "slide"
        end = "%.2f,%.2f" % steps[-1]
        print(
            f"{kind} from {x:.2f},{y:.2f} facing {angle}: got {got:.2f} cells, to {end}",
            "IN A WALL" * bool(inside),
        )
print(
    f"{len(walks) - bad} of {len(walks)} walks fine: {crossings} crossings, "
    f"{sum(w[3] == 0 for w in walks)} of them up a ledge, {len(walks) - crossings} slides"
)
sys.exit(bool(bad))

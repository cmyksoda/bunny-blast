#!/usr/bin/env python3
"""Puts an imp somewhere in view of the player, 600 times, and checks which of its tiles show against what
steps, arches, and walls in between leave to be seen. A tile may be half hidden, and is judged by its middle."""

import math, os, random, re, subprocess, sys
import level

build = os.path.abspath(os.environ.get("OUT") or f"{level.root}/project-data/build")
sym = {
    m[2]: int(m[1], 16)
    for m in re.finditer(r"al (\w+) \.(\w+)", open(f"{build}/longshot.lbl").read())
}
names = "px py theta eye frame_begin frozen start_over close kind state xlo xhi ylo yhi status oami sprbot sprrow bobbed".split()
SLACK = 7  # pixels a tile's middle may be on the wrong side, over what half a tile already allows


def spans(x, y, eye, angle, column, depth):
    """First and last pixel of the view that show something at that depth in a column, None: a wall"""
    side = (column * 8 + 4 - 128) / 128
    dx = math.cos(angle) - math.sin(angle) * side
    dy = math.sin(angle) + math.cos(angle) * side
    top, end, here = 0, 160, None
    line = lambda height, z: 80 + 146 * (eye - height) / 64 / z
    for n in range(1, int(depth * 64)):
        z = n / 64
        there = level.sector(x + dx * z, y + dy * z)
        if there == here:
            continue
        if there in level.solid or there in level.doors:
            return None
        for c in filter(None, (here, there)):
            end = min(end, line(level.heights[c][0], z))
            top = (
                max(top, line(level.heights[c][1], z)) if c not in SKY or there not in SKY else top
            )
        here = there
    return top, end


def fits(x, y):
    """The player can stand here, not half inside a wall or a ledge."""
    around = [level.sector(x + a, y + b) for a in (-0.32, 0.32) for b in (-0.32, 0.32)]
    return level.standable(x, y) and all(
        c not in level.solid and level.heights[c][0] <= level.floor(x, y) + 24 for c in around
    )


SKY = set(re.findall(r"^open\s+(\S) +\d+ +\d+ +\S+ +sky/", level.head, re.M))
random.seed(3)
tests = []
while len(tests) < 600:
    x, y = random.uniform(1, 23), random.uniform(1, 23)
    turn = random.randrange(256)
    away, side = random.uniform(0.8, 6), random.uniform(-0.5, 0.5)
    a = turn * math.tau / 256
    ix = x + away * (math.cos(a) - side * math.sin(a))
    iy = y + away * (math.sin(a) + side * math.cos(a))
    if not (1 < ix < 23 and 1 < iy < 23 and fits(x, y) and level.standable(ix, iy)):
        continue
    if spans(x, y, level.floor(x, y) + 48, a, 16 + round(side * 16), away):
        tests.append((x, y, turn, level.floor(x, y) + 48, ix, iy, away))

lua = "SYM={" + ",".join(f"{n}={sym[n]}" for n in names) + "}\nTESTS={"
lua += (
    ",".join(
        "{%d,%d,%d,%d,%d,%d}" % (x * 256, y * 256, t, e, ix * 256, iy * 256)
        for x, y, t, e, ix, iy, _ in tests
    )
    + "}\n"
)
lua += """
local mem, i, runs = emu.memType.nesDebug, 1, 0
local function on(name, f) emu.addMemoryCallback(f, emu.callbackType.exec, SYM[name], SYM[name], emu.cpuType.nes) end
on("start_over", function() emu.write(SYM.frozen, 1, mem) end)
on("frame_begin", function()
  local p = TESTS[i]
  if not p then emu.stop(0) return end
  emu.write(SYM.px, p[1] & 255, mem) emu.write(SYM.px + 1, p[1] >> 8, mem)
  emu.write(SYM.py, p[2] & 255, mem) emu.write(SYM.py + 1, p[2] >> 8, mem)
  emu.write(SYM.theta, p[3], mem) emu.write(SYM.eye, p[4], mem)
  for k = 0, 19 do emu.write(SYM.kind + k, k == 0 and 1 or 0, mem) emu.write(SYM.close + k, k == 0 and 1 or 0, mem) end
  emu.write(SYM.state, 1, mem)
  emu.write(SYM.xlo, p[5] & 255, mem) emu.write(SYM.xhi, p[5] >> 8, mem)
  emu.write(SYM.ylo, p[6] & 255, mem) emu.write(SYM.yhi, p[6] >> 8, mem)
end)
on("status", function()
  runs = runs + 1
  if runs < 4 then return end
  runs = 0
  local parts = {}
  for a = OAM + 4 * WAND, OAM + emu.read(SYM.oami, mem) - 1, 4 do
    parts[#parts + 1] = emu.read(a, mem) .. "," .. emu.read(a + 3, mem)
  end
  print("L " .. i .. " " .. emu.read(SYM.sprbot, mem) .. " " .. emu.read(SYM.sprrow, mem) .. " " .. emu.read(SYM.bobbed, mem) .. " " .. table.concat(parts, " "))
  i = i + 1
end)
"""
source = open(f"{level.root}/src/game.s").read()
oam = int(re.search(r"^OAM += \$(\w+)", source, re.M)[1], 16)
top = int(re.search(r"^TOP_ROW += (\d+)", open(f"{build}/bake.inc").read(), re.M)[1]) * 8
shapes = open(f"{build}/bake.inc").read()
wand = eval("*".join(re.search(rf"SPR_WAND_{k} = (\d+)", shapes)[1] for k in ("COLS", "ROWS"))) + 1
open(f"{build}/ledges.lua", "w").write(f"OAM, WAND = {oam}, {wand}\n" + lua)
mesen = f"{level.root}/project-data/tools/mesen/Mesen"
run = subprocess.run(
    [mesen, "--testrunner", "--timeout=600", f"{build}/longshot.nes", f"{build}/ledges.lua"],
    capture_output=True,
    text=True,
)
got = [l.split() for l in run.stdout.splitlines() if l.startswith("L ")]
seen = trimmed = bad = 0
for _, i, bottom, rows, bobbed, *parts in got:
    x, y, turn, eye, ix, iy, away = tests[int(i) - 1]
    rows = int(rows)
    if not parts or len(parts) % rows:
        continue
    for n, part in enumerate(parts):
        shown_y, px = map(int, part.split(","))
        shown = shown_y < 0xF0
        middle = int(bottom) + int(bobbed) - top - 16 * (rows - n % rows) + 8
        if not 0 < middle < 160:
            continue
        span = spans(x, y, eye, turn * math.tau / 256, (px + 4) // 8, away - 0.05)
        if not span:
            continue
        seen += shown
        trimmed += not shown
        inside = min(middle - span[0], span[1] - middle)
        if shown and inside < -SLACK or not shown and inside > SLACK:
            bad += 1
            if bad <= 12:
                print(
                    f"{x:.2f} {y:.2f} {turn} imp at {ix:.2f} {iy:.2f}, {away:.1f} away: tile at {px},{middle} "
                    f"{'shows' if shown else 'is gone'}, open from {span[0]:.0f} to {span[1]:.0f}"
                )
print(f"{len(got)} imps: {seen} tiles show, {trimmed} are hidden, {bad} of them wrong")
sys.exit(bad > (seen + trimmed) // 100 or len(got) < len(tests))

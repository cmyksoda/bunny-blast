#!/usr/bin/env python3
"""Walks the player across every edge between two kinds of floor, both ways, in the running ROM.
Shut doors have to open on the way. Fails if any crossing gets stuck."""

import os, re, subprocess, sys

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
build = f"{root}/project-data/build"
sym = {
    m[2]: int(m[1], 16)
    for m in re.finditer(r"al (\w+) \.(\w+)", open(f"{build}/longshot.lbl").read())
}
names = "px py theta hearts over".split()
text = open(f"{root}/levels/star-cafe.txt").read()
rows = text.split("\nmap\n")[1].split()
solid = set(re.findall(r"^solid (\S)", text, re.M))

# x, y, how the crossing moves, and the view angle for it
crossings = [
    (x, y, dx, dy, angle)
    for y, row in enumerate(rows)
    for x, here in enumerate(row)
    for dx, dy, angle in ((1, 0, 0), (0, 1, 64), (-1, 0, 128), (0, -1, 192))
    if here not in solid
    and rows[y + dy][x + dx] not in solid
    and rows[y + dy][x + dx] != here
]

lua = "SYM={" + ",".join(f"{n}={sym[n]}" for n in names) + "}\nWALKS={"
lua += ",".join("{%d,%d,%d,%d,%d}" % c for c in crossings) + "}\n"
lua += """
local mem = emu.memType.nesDebug
local n, walk, waited = 0, 0, 0
emu.addEventCallback(function()
  emu.setInput({start = n >= 60 and n < 70, up = walk > 0}, 0)
end, emu.eventType.inputPolled)
local function put(a, cell)
  emu.write(a, 128, mem) emu.write(a + 1, cell, mem)
end
emu.addEventCallback(function()
  n, waited = n + 1, waited + 1
  if n < 180 then return end
  local w = WALKS[walk]
  local there = w and emu.read(SYM.px + 1, mem) == w[1] + w[3] and emu.read(SYM.py + 1, mem) == w[2] + w[4]
  if w and not there and waited < 240 then return end
  if w then print(string.format("W %d %d", walk, there and waited or 0)) end
  walk, waited = walk + 1, 0
  w = WALKS[walk]
  if not w then emu.stop(0) return end
  put(SYM.px, w[1]) put(SYM.py, w[2])
  emu.write(SYM.theta, w[5], mem) emu.write(SYM.hearts, 99, mem) emu.write(SYM.over, 0, mem)
end, emu.eventType.endFrame)
"""
open(f"{build}/walk.lua", "w").write(lua)
mesen = f"{root}/project-data/tools/mesen/Mesen"
out = subprocess.run(
    [mesen, "--testrunner", "--timeout=900", f"{build}/longshot.nes", f"{build}/walk.lua"],
    stdout=subprocess.PIPE,
    text=True,
).stdout
took = {int(m[1]): int(m[2]) for m in re.finditer(r"W (\d+) (\d+)", out)}
stuck = [c for i, c in enumerate(crossings, 1) if not took.get(i)]
for x, y, dx, dy, _ in stuck:
    print(f"stuck going from {x},{y} ({rows[y][x]}) to {x + dx},{y + dy} ({rows[y + dy][x + dx]})")
print(f"{len(crossings) - len(stuck)} of {len(crossings)} crossings walked")
sys.exit(bool(stuck))

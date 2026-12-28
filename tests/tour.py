#!/usr/bin/env python3
"""Walks the player from the start to every imp and pickup in the running ROM, and back again,
without ever being moved by hand. Fails if the way is blocked. Imps are kept away."""

import os, re, subprocess, sys
import level

build = os.path.abspath(os.environ.get("OUT") or f"{level.root}/project-data/build")
sym = {
    m[2]: int(m[1], 16)
    for m in re.finditer(r"al (\w+) \.(\w+)", open(f"{build}/longshot.lbl").read())
}
names = "px py theta hearts over kind".split()
way = level.tour()

lua = "SYM={" + ",".join(f"{n}={sym[n]}" for n in names) + "}\nWAY={"
lua += ",".join("{%d,%d}" % (round(x * 256), round(y * 256)) for x, y in way) + "}\n"
lua += """
local mem = emu.memType.nesDebug
local n, at, since = 0, 2, 0
local function pos(a) return emu.read(a, mem) + emu.read(a + 1, mem) * 256 end
emu.addEventCallback(function()
  emu.setInput({start = n >= 60 and n < 70, up = n > 180}, 0)
end, emu.eventType.inputPolled)
emu.addEventCallback(function()
  n, since = n + 1, since + 1
  if n < 180 then return end
  for i = 0, 15 do if emu.read(SYM.kind + i, mem) == 1 then emu.write(SYM.kind + i, 0, mem) end end
  emu.write(SYM.hearts, 50, mem) emu.write(SYM.over, 0, mem)
  local x, y = pos(SYM.px), pos(SYM.py)
  while WAY[at] and math.max(math.abs(WAY[at][1] - x), math.abs(WAY[at][2] - y)) < 40 do at, since = at + 1, 0 end
  if not WAY[at] or since > 400 then
    print(string.format("T %d %.2f %.2f %d", at - 1, x / 256, y / 256, n))
    emu.stop(0) return
  end
  emu.write(SYM.theta, math.floor(math.atan(WAY[at][2] - y, WAY[at][1] - x) * 128 / math.pi + 0.5) & 255, mem)
end, emu.eventType.endFrame)
"""
open(f"{build}/tour.lua", "w").write(lua)
mesen = f"{level.root}/project-data/tools/mesen/Mesen"
out = subprocess.run(
    [mesen, "--testrunner", "--timeout=900", f"{build}/longshot.nes", f"{build}/tour.lua"],
    stdout=subprocess.PIPE,
    text=True,
).stdout
got, x, y, frames = re.search(r"T (\d+) (\S+) (\S+) (\d+)", out).groups()
print(
    f"{got} of {len(way)} points walked, {len(way) / 8:.0f} cells in {int(frames) // 60} seconds, "
    f"to {x},{y}"
)
sys.exit(int(got) < len(way))

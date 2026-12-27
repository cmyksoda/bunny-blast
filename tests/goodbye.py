#!/usr/bin/env python3
"""The last imp was loved, and the player is already behind a shut door: the game still has to be won."""

import os, re, subprocess, sys

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
build = os.path.abspath(os.environ.get("OUT") or f"{root}/project-data/build")
sym = {
    m[2]: int(m[1], 16)
    for m in re.finditer(r"al (\w+) \.(\w+)", open(f"{build}/longshot.lbl").read())
}
names = "px py kind state timer grumpy over".split()
lua = "SYM = {" + ",".join(f"{n}={sym[n]}" for n in names) + "}\n"
lua += """
local mem = emu.memType.nesDebug
local n = 0
local function rd(a) return emu.read(a, mem) end
local function wr(a, v) emu.write(a, v, mem) end
emu.addEventCallback(function() emu.setInput({start = n >= 60 and n < 70}, 0) end, emu.eventType.inputPolled)
emu.addEventCallback(function()
  n = n + 1
  if n == 240 then
    -- the imp farthest from the start stays, about to leave
    local far, away = nil, -1
    for i = 0, 19 do
      if rd(SYM.kind + i) == 1 then
        local d = math.abs(rd(SYM.kind + 40 + i) - rd(SYM.px + 1)) + math.abs(rd(SYM.kind + 80 + i) - rd(SYM.py + 1))
        if d > away then far, away = i, d end
      end
    end
    for i = 0, 19 do if i ~= far then wr(SYM.kind + i, 0) end end
    wr(SYM.grumpy, 1) wr(SYM.state + far, 2) wr(SYM.timer + far, 24)
    print("AWAY " .. away)
  end
  if n > 240 and rd(SYM.over) == 1 then print("WON " .. n - 240) emu.stop(0) end
  if n > 600 then print("NEVER") emu.stop(1) end
end, emu.eventType.endFrame)
"""
open(f"{build}/goodbye.lua", "w").write(lua)
out = subprocess.run(
    [
        f"{root}/project-data/tools/mesen/Mesen",
        "--testrunner",
        f"{build}/longshot.nes",
        f"{build}/goodbye.lua",
    ],
    capture_output=True,
    text=True,
    timeout=300,
).stdout
result = [l for l in out.splitlines() if l.startswith(("AWAY", "WON", "NEVER"))]
print(" ".join(result) or out[-300:])
sys.exit("WON" not in " ".join(result))

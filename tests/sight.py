#!/usr/bin/env python3
"""Puts an imp at known spots around the player and checks where the game sees it (scale and column)."""

import math, os, random, re, subprocess, sys

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
build = os.path.abspath(os.environ.get("OUT") or f"{root}/project-data/build")
sym = {
    m[2]: int(m[1], 16)
    for m in re.finditer(r"al (\w+) \.(\w+)", open(f"{build}/longshot.lbl").read())
}
bias = int(re.search(r"^S_BIAS = (\d+)", open(f"{build}/bake.inc").read(), re.M)[1])
random.seed(5)
X, Y, tests = 11.5, 5.5, []
for d in (0.15, 0.2, 0.3, 0.5, 0.8, 1.1, 1.5, 1.9, 2.1, 2.6, 3, 3.9, 4.2, 5, 6.5, 8, 9.5, 12):
    for t in range(0, 256, 32):
        tests.append((d, 0, t))
    for _ in range(12):
        tests.append((d, random.uniform(-0.6, 0.6), random.randrange(256)))
poses = []
for d, off, t in tests:
    a = t * math.tau / 256 + off
    poses.append((round((X + d * math.cos(a)) * 256), round((Y + d * math.sin(a)) * 256), t))
names = "kind xlo xhi ylo yhi seen px py theta frozen frame_begin found fscale fcol found_at draw_thing".split()
lua = (
    "S={"
    + ",".join(f"{n}={sym[n]}" for n in names)
    + "}\nP={"
    + ",".join("{%d,%d,%d}" % p for p in poses)
    + "}\n"
)
lua += (
    f"PX,PY={int(X * 256)},{int(Y * 256)}\n"
    + """
local mem, n, i = emu.memType.nesDebug, 0, 0
local w = function(a, v) emu.write(a, v, mem) end
local r = function(a) return emu.read(a, mem) end
emu.addEventCallback(function() emu.setInput({start = n > 60 and n < 66}, 0) end, emu.eventType.inputPolled)
emu.addEventCallback(function() n = n + 1 end, emu.eventType.endFrame)
local pics, drawn = 0, "0 0"
emu.addMemoryCallback(function()
  local k = r(S.found_at)
  if k < 8 and r(S.found + k) == 2 and r(S.fscale + k) > 0 then drawn = r(S.fscale + k) .. " " .. r(S.fcol + k) end
end, emu.callbackType.exec, S.draw_thing, S.draw_thing, emu.cpuType.nes)
emu.addMemoryCallback(function()
  if n < 100 then return end
  pics = pics + 1
  if pics % 3 ~= 0 then return end
  if i > 0 then print("V " .. i .. " " .. r(S.seen + 2) .. " " .. drawn) end
  i = i + 1
  local p = P[i]
  if not p then emu.stop(0) return end
  w(S.frozen, 1)
  for k = 0, 14 do w(S.kind + k, k == 2 and 1 or 0) end
  w(S.xlo + 2, p[1] & 255) w(S.xhi + 2, p[1] >> 8) w(S.ylo + 2, p[2] & 255) w(S.yhi + 2, p[2] >> 8)
  w(S.px, PX & 255) w(S.px + 1, PX >> 8) w(S.py, PY & 255) w(S.py + 1, PY >> 8) w(S.theta, p[3])
end, emu.callbackType.exec, S.frame_begin, S.frame_begin, emu.cpuType.nes)
"""
)
open(f"{build}/sight.lua", "w").write(lua)
out = subprocess.run(
    [
        f"{root}/project-data/tools/mesen/Mesen",
        "--testrunner",
        "--timeout=300",
        f"{build}/longshot.nes",
        f"{build}/sight.lua",
    ],
    capture_output=True,
    text=True,
).stdout
got = [tuple(map(int, l.split()[1:])) for l in out.splitlines() if l.startswith("V ")]
bad = 0
for i, seen, s, c in got:
    d, off, t = tests[i - 1]
    scale, column = 45 * math.log2(146 / (64 * d * math.cos(off))) + bias, 128 + 128 * math.tan(off)
    ok = (
        seen
        and abs(s - scale) <= 5
        and abs(c - column) <= 10
        or not seen
        and (d > 7.4 or scale > bias + 116)  # out of the game's sight, or in the player's face
    )
    bad += not ok
    if not ok or "-v" in sys.argv:
        print(
            f"{d:4.1f} cells, {math.degrees(off):6.1f} degrees off, facing {t:3d}: "
            + (f"scale {s} column {c}" if seen else "not seen")
            + f", should be {scale:.0f} and {column:.0f}"
        )
print(f"{len(got) - bad} of {len(tests)} spots seen where they are")
sys.exit(bad > 0 or len(got) < len(tests))

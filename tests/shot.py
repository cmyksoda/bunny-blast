#!/usr/bin/env python3
"""Screenshots of the running ROM: shot.py out.png x y theta eye [x y theta eye ...] (cells, 0-255, units)"""

import os, re, subprocess, sys

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
build = os.path.abspath(os.environ.get("OUT") or f"{root}/project-data/build")
out, args = sys.argv[1], [float(a) for a in sys.argv[2:]]
poses = [
    (int(args[i] * 256), int(args[i + 1] * 256), int(args[i + 2]), int(args[i + 3]))
    for i in range(0, len(args), 4)
]
sym = {
    m[2]: int(m[1], 16)
    for m in re.finditer(r"al (\w+) \.(\w+)", open(f"{build}/longshot.lbl").read())
}
lua = (
    "SYM={"
    + ",".join(f"{n}={sym[n]}" for n in "px py theta eye frame_begin frozen start_over".split())
    + "}\nPOSES={"
    + ",".join("{%d,%d,%d,%d}" % p for p in poses)
    + "}\n"
)
lua += """
local mem, i, n = emu.memType.nesDebug, 1, 0
emu.addMemoryCallback(function() emu.write(SYM.frozen, 1, mem) end, emu.callbackType.exec, SYM.start_over, SYM.start_over, emu.cpuType.nes)
emu.addMemoryCallback(function()
  local p = POSES[i]
  if not p then return end
  emu.write(SYM.px, p[1] & 255, mem) emu.write(SYM.px + 1, p[1] >> 8, mem)
  emu.write(SYM.py, p[2] & 255, mem) emu.write(SYM.py + 1, p[2] >> 8, mem)
  emu.write(SYM.theta, p[3], mem) emu.write(SYM.eye, p[4], mem)
end, emu.callbackType.exec, SYM.frame_begin, SYM.frame_begin, emu.cpuType.nes)
emu.addEventCallback(function()
  n = n + 1
  if n == (i == 1 and 60 or 30) then
    local b = emu.getScreenBuffer()
    local t = {}
    for k = 1, #b do t[k] = string.format("%06x", b[k] & 0xFFFFFF) end
    print("SHOT " .. table.concat(t))
    n, i = 0, i + 1
    if i > #POSES then emu.stop(0) end
  end
end, emu.eventType.endFrame)
"""
open(f"{build}/shot.lua", "w").write(lua)
run = subprocess.run(
    [
        f"{root}/project-data/tools/mesen/Mesen",
        "--testrunner",
        f"{build}/longshot.nes",
        f"{build}/shot.lua",
    ],
    capture_output=True,
    text=True,
    timeout=300,
)
shots = [l[5:] for l in run.stdout.splitlines() if l.startswith("SHOT")]
rows = []
h = len(shots[0]) // 6 // 256
across = min(3, len(shots))
black = "282828" * 256
for i in range(0, len(shots), across):
    group = shots[i : i + across] + [black * h] * (across - len(shots[i : i + across]))
    for y in range(h):
        rows.append("".join(g[y * 1536 : (y + 1) * 1536] for g in group))
raw = bytes.fromhex("".join(rows))
subprocess.run(
    [
        "ffmpeg",
        "-v",
        "error",
        "-y",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgb24",
        "-s",
        f"{256 * across}x{len(rows)}",
        "-i",
        "-",
        "-vf",
        "scale=iw*2:-1:flags=neighbor",
        out,
    ],
    input=raw,
    check=True,
)
print(len(shots), "shots,", h, "lines each")

#!/usr/bin/env python3
"""The 20 fps check: plays the real game (imps, music, late columns and all) from every open cell in
16 directions, and reports video frames per picture and columns copied. With "crowd", four angry imps
stand 1 to 3 cells ahead at every spot. sweep.py [angles per spot] [crowd]"""

import math, os, re, subprocess, sys

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
build = f"{root}/project-data/build"
crowd = "crowd" in sys.argv
turns = next((int(a) for a in sys.argv[1:] if a.isdigit()), 16)
head, cells = open(f"{root}/levels/star-cafe.txt").read().split("\nmap\n")
cells = cells.split("\n")[:24]
floor = {
    m[1]: int(m[2]) for m in re.finditer(r"^open\s+(\S) (\d+) +(\d+)", head, re.M) if m[3] != m[2]
}
spots = [(x, y, f) for y in range(24) for x in range(24) if cells[y][x] in floor for f in (90, 166)]
poses = [
    (x * 256 + f, y * 256 + f, int(t * 256 / turns) + (f > 128) * 5)
    for x, y, f in spots
    for t in range(turns)
]
sym = {
    m[2]: int(m[1], 16)
    for m in re.finditer(r"al (\w+) \.(\w+)", open(f"{build}/longshot.lbl").read())
}
names = "px py theta hearts over frame_begin late_column irq_upload vcount kind xlo xhi ylo yhi state".split()
lua = (
    "SYM={"
    + ",".join(f"{n}={sym[n]}" for n in names)
    + "}\nPOSES={"
    + ",".join("{%d,%d,%d}" % p for p in poses)
    + "}\n"
)


def ahead(x, y, t):
    a = t * math.tau / 256
    spots = [
        (
            round(x + 256 * (d * math.cos(a) - s * math.sin(a))),
            round(y + 256 * (d * math.sin(a) + s * math.cos(a))),
        )
        for d, s in ((1, 0.3), (1.5, -0.6), (2.2, 0.2), (3, 1))
    ]
    return "{" + ",".join("{%d,%d}" % (max(px, 0), max(py, 0)) for px, py in spots) + "}"


lua += "CROWD={" + (",".join(ahead(*p) for p in poses) if crowd else "") + "}\n"
lua += """
local mem, n, i, pic, last, copies, before = emu.memType.nesDebug, 0, 1, 0, nil, 0, 0
local function on(name, f) emu.addMemoryCallback(f, emu.callbackType.exec, SYM[name], SYM[name], emu.cpuType.nes) end
emu.addEventCallback(function() emu.setInput({start = n > 60 and n < 66}, 0) end, emu.eventType.inputPolled)
emu.addEventCallback(function() n = n + 1 end, emu.eventType.endFrame)
on("late_column", function() copies = copies + 1 end)
on("frame_begin", function()
  local p = POSES[i]
  if not p then emu.stop(0) return end
  emu.write(SYM.px, p[1] & 255, mem) emu.write(SYM.px + 1, p[1] >> 8, mem)
  emu.write(SYM.py, p[2] & 255, mem) emu.write(SYM.py + 1, p[2] >> 8, mem)
  emu.write(SYM.theta, p[3], mem)
  for k, at in ipairs(CROWD[i] or {}) do
    emu.write(SYM.kind + k, 1, mem) emu.write(SYM.state + k, 1, mem)
    emu.write(SYM.xlo + k, at[1] & 255, mem) emu.write(SYM.xhi + k, at[1] >> 8, mem)
    emu.write(SYM.ylo + k, at[2] & 255, mem) emu.write(SYM.yhi + k, at[2] >> 8, mem)
  end
  emu.write(SYM.hearts, 50, mem) emu.write(SYM.over, 0, mem)
  before, copies = copies, 0
end)
on("irq_upload", function()
  if n < 100 then return end
  pic = pic + 1
  -- Three pictures a spot: arrive, settle, measure. Drawing of the next one may have begun.
  if pic == 3 then print("W " .. i .. " " .. n - last .. " " .. math.max(copies, before)) i, pic = i + 1, 0 end
  last = n
end)
"""
open(f"{build}/sweep.lua", "w").write(lua)
run = subprocess.run(
    [
        f"{root}/project-data/tools/mesen/Mesen",
        "--testrunner",
        "--timeout=3000",
        f"{build}/longshot.nes",
        f"{build}/sweep.lua",
    ],
    capture_output=True,
    text=True,
    timeout=3100,
)
got = [
    (int(a) - 1, int(b), int(c))
    for _, a, b, c in (l.split() for l in run.stdout.splitlines() if l.startswith("W "))
]
worst, pace = {}, {}
for i, f, c in got:
    k = poses[i][0] >> 8, poses[i][1] >> 8
    worst[k] = max(worst.get(k, 0), c)
    pace[f] = pace.get(f, 0) + 1
for y in range(24):
    print("".join(f"{worst[x, y]:4.0f}" if (x, y) in worst else "   ." for x in range(24)))
c = sorted(g[2] for g in got)
print(
    f"{len(got)} of {len(poses)} views played. Video frames per picture:",
    ", ".join(f"{k}: {v}" for k, v in sorted(pace.items())),
)
print(
    f"columns copied (of 28): none in {100 * sum(v == 0 for v in c) / len(c):.0f}% of views, "
    f"mean {sum(c) / len(c):.1f}, "
    f"95th percentile {c[len(c) * 95 // 100]:.0f}, most {c[-1]:.0f}"
)
some = [n for n in c if n]
if some:
    print(
        f"views with copies: {len(some)} of {len(c)}. "
        f"Columns copied in those: typically {some[len(some) // 2]}, "
        f"mean {sum(some) / len(some):.1f}, most {some[-1]}"
    )
slow = [g for g in got if g[1] > 3]
for i, f, n in slow[:8]:
    print("  slow: %.2f %.2f %d took %d" % (poses[i][0] / 256, poses[i][1] / 256, poses[i][2], f))
sys.exit(bool(slow) or len(got) < len(poses))

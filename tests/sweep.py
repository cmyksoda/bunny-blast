#!/usr/bin/env python3
"""The 20 fps check: plays the real game (imps, music, late columns and all) from every open cell in
16 directions, and reports video frames per picture and columns copied. With "crowd", four angry imps
stand 1 to 3 cells ahead at every spot. sweep.py [angles per spot] [crowd] [jobs=4]"""

import math, os, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
import level

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
build = os.path.abspath(os.environ.get("OUT") or f"{root}/project-data/build")
crowd = "crowd" in sys.argv
turns = next((int(a) for a in sys.argv[1:] if a.isdigit()), 16)
jobs = next(
    (int(a[5:]) for a in sys.argv if a.startswith("jobs=")), 4
)  # emulators at once, 0.3 GB each
spots = [
    (x, y, f)
    for y in range(24)
    for x in range(24)
    for f in (90, 166)
    if level.standable(x + f / 256, y + f / 256)
]
poses = [
    (x * 256 + f, y * 256 + f, int(t * 256 / turns) + (f > 128) * 5)
    for x, y, f in spots
    for t in range(turns)
]
sym = {
    m[2]: int(m[1], 16)
    for m in re.finditer(r"al (\w+) \.(\w+)", open(f"{build}/longshot.lbl").read())
}
names = "px py theta hearts over frame_begin late_column irq_upload vcount posed kind xlo xhi ylo yhi state close nfound".split()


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


LUA = """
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
  emu.write(SYM.posed, 0, mem)       -- drawn anew, as if the player were moving
  for k, at in ipairs(CROWD[i] or {}) do
    emu.write(SYM.kind + k, 1, mem) emu.write(SYM.state + k, 1, mem)
    emu.write(SYM.xlo + k, at[1] & 255, mem) emu.write(SYM.xhi + k, at[1] >> 8, mem)
    emu.write(SYM.ylo + k, at[2] & 255, mem) emu.write(SYM.yhi + k, at[2] >> 8, mem)
  end
  -- The game takes a second to find out who is near, and nobody jumps around like this in play.
  for k = 0, 19 do
    local function off(hi, at) return math.abs(emu.read(SYM[hi] + k, mem) - (at >> 8)) end
    local near = emu.read(SYM.kind + k, mem) > 0 and off("xhi", p[1]) <= 9 and off("yhi", p[2]) <= 9
    emu.write(SYM.close + k, near and 1 or 0, mem)
  end
  emu.write(SYM.hearts, 50, mem) emu.write(SYM.over, 0, mem)
  before, copies = copies, 0
end)
on("irq_upload", function()
  if n < 100 then return end
  pic = pic + 1
  -- Three pictures a spot: arrive, settle, measure. Drawing of the next one may have begun.
  if pic == 3 then print("W " .. i .. " " .. n - last .. " " .. math.max(copies, before) .. " " .. emu.read(SYM.nfound, mem)) i, pic = i + 1, 0 end
  last = n
end)
"""


def play(job):
    """Plays every so many poses in an emulator of its own"""
    mine = range(job, len(poses), jobs)
    tables = "SYM={" + ",".join(f"{n}={sym[n]}" for n in names) + "}\n"
    tables += "POSES={" + ",".join("{%d,%d,%d}" % poses[i] for i in mine) + "}\n"
    tables += "CROWD={" + (",".join(ahead(*poses[i]) for i in mine) if crowd else "") + "}\n"
    script = f"{build}/sweep-{job}.lua"
    open(script, "w").write(tables + LUA)
    run = subprocess.run(
        [
            f"{root}/project-data/tools/mesen/Mesen",
            "--testrunner",
            "--timeout=3000",
            f"{build}/longshot.nes",
            script,
        ],
        capture_output=True,
        text=True,
        timeout=3100,
    )
    lines = [l.split() for l in run.stdout.splitlines() if l.startswith("W ")]
    return [(mine[int(a) - 1], int(b), int(c), int(d)) for _, a, b, c, d in lines]


with ThreadPoolExecutor(jobs) as pool:
    got = sorted(sum(pool.map(play, range(jobs)), []))
worst, pace = {}, {}
for i, f, c, _ in got:
    k = poses[i][0] >> 8, poses[i][1] >> 8
    worst[k] = max(worst.get(k, 0), c)
    pace[f] = pace.get(f, 0) + 1
for y in range(24):
    print("".join(f"{worst[x, y]:4.0f}" if (x, y) in worst else "   ." for x in range(24)))
found = [g[3] for g in got]
print("things in view:", ", ".join(f"{k}: {found.count(k)}" for k in sorted(set(found))))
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
for i, f, n, _ in slow[:8]:
    print("  slow: %.2f %.2f %d took %d" % (poses[i][0] / 256, poses[i][1] / 256, poses[i][2], f))
sys.exit(bool(slow) or len(got) < len(poses))

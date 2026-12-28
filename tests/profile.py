#!/usr/bin/env python3
"""Where the render cycles go, by routine, summed over a few poses: profile.py [pose ...]"""

import os, re, subprocess, sys

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
build = os.path.abspath(os.environ.get("OUT") or f"{root}/project-data/build")
poses = [int(a) for a in sys.argv[1:]] or [0, 2, 5, 6]
want = [l.split(" ", 6) for l in open(f"{build}/expect.txt")]
syms = [
    (int(m[1], 16), m[2])
    for m in re.finditer(r"al (\w+) \.(\w+)", open(f"{build}/longshot.lbl").read())
]
sym = {n: a for a, n in syms}
code = sorted(
    (a, n)
    for a, n in syms
    if (0x7900 <= a < 0x8000 or a >= 0xE000) and not re.match(r"(constt|constb)_\d|__|LOCAL|@", n)
)
lua = (
    "SYM={"
    + ",".join(
        f"{n}={sym[n]}"
        for n in "px py theta eye frame_begin frame_done nmi irq frozen start_over nmi_end top_end split_end below_end wait_end upload_end cbank".split()
    )
    + "}\n"
)
lua += "POSES={" + ",".join("{%s}" % ",".join(want[i][:4]) for i in poses) + "}\n"
lua += """
local mem, n, on, last, pc0 = emu.memType.nesDebug, 0, false, 0, 0
local cost, hits = {}, {}
local inside, resume = false, false
local function now() return emu.getState()["cpu.cycleCount"] end
emu.addMemoryCallback(function(a)
  if a >= 0xC000 and a < 0xE000 then a = a + (emu.read(SYM.cbank, mem) << 16) end
  if a == SYM.start_over then emu.write(SYM.frozen, 1, mem)
  elseif a == SYM.frame_begin then
    n = n + 1
    local p = POSES[n]
    if not p then
      for k, v in pairs(cost) do print("PC", k, v, hits[k]) end
      emu.stop(0) return
    end
    emu.write(SYM.px, p[1] & 255, mem) emu.write(SYM.px + 1, p[1] >> 8, mem)
    emu.write(SYM.py, p[2] & 255, mem) emu.write(SYM.py + 1, p[2] >> 8, mem)
    emu.write(SYM.theta, p[3], mem) emu.write(SYM.eye, p[4], mem)
    on, last, pc0 = true, now(), a
  elseif a == SYM.nmi or a == SYM.irq then
    inside = true
  elseif a == SYM.nmi_end or a == SYM.top_end or a == SYM.split_end or a == SYM.below_end
      or a == SYM.wait_end or a == SYM.upload_end then
    inside, resume = false, true
  elseif inside then
    return
  elseif on and resume then          -- first instruction after an interrupt: drop its time
    last, pc0, resume = now(), a, false
  elseif on then
    local t = now()
    cost[pc0] = (cost[pc0] or 0) + t - last
    hits[pc0] = (hits[pc0] or 0) + 1
    last, pc0 = t, a
    if a == SYM.frame_done then on = false end
  end
end, emu.callbackType.exec, 0x7900, 0xFFFF, emu.cpuType.nes)
"""
open(f"{build}/profile.lua", "w").write(lua)
out = subprocess.run(
    [
        f"{root}/project-data/tools/mesen/Mesen",
        "--testrunner",
        f"{build}/longshot.nes",
        f"{build}/profile.lua",
    ],
    capture_output=True,
    text=True,
    timeout=900,
).stdout
import bisect

addrs = [a for a, _ in code]
cuts = [(sym[n], n) for n in ("meet", "meet_home", "enter_cut", "slant_face", "point_side")]
cut_addrs = [a for a, _ in cuts]
DRAW = "const_rows constt_0_0 constb_0_0".split()
draw = [(0xC000, "?")] + sorted((sym[n], n) for n in DRAW)
draw_addrs = [a for a, _ in draw]
total, calls, by = 0, {}, {}
for l in out.splitlines():
    if not l.startswith("PC"):
        continue
    _, pc, cyc, hit = l.split()
    pc, cyc, hit = int(pc), int(float(cyc)), int(hit)
    bank, pc = pc >> 16, pc & 0xFFFF
    # Banks share these addresses, so each has its own names.
    here, at = (
        (cuts, cut_addrs) if bank == 0x80 | 91 else (draw, draw_addrs) if bank else (code, addrs)
    )
    name = here[bisect.bisect(at, pc) - 1][1]
    if bank >= 0x80 | 96:
        name = "floors and ceilings"
    if pc < 0x8000:
        name = "rays"
    by[name] = by.get(name, 0) + cyc
    if pc == sym.get(name):
        calls[name] = hit
    total += cyc
print(f"{total / len(poses):.0f} cycles a frame over poses {poses} (interrupts left out)")
for n, c in sorted(by.items(), key=lambda x: -x[1])[:34]:
    k = calls.get(n)
    print(
        f"{c / len(poses):8.0f} {100 * c / total:5.1f}%  {n}"
        + (f"  x{k / len(poses):.0f} @ {c / k:.0f}" if k else "")
    )

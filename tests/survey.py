#!/usr/bin/env python3
"""Times the ROM from every open cell of a level and prints each cell's worst view (thousands of cycles).
survey.py [x0 y0 x1 y1]: only those cells"""

import os, re, subprocess, sys

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
build = f"{root}/project-data/build"
level = f"{root}/levels/star-cafe.txt"
BUDGET = int(os.environ.get("BUDGET", 72000))
head, cells = open(level).read().split("\nmap\n")
cells = cells.split("\n")[:24]
floor = {
    m[1]: int(m[2]) for m in re.finditer(r"^open\s+(\S) (\d+) +(\d+)", head, re.M) if m[3] != m[2]
}  # not shut doors
x0, y0, x1, y1 = [int(a) for a in sys.argv[1:5]] or [0, 0, 23, 23]
spots = [
    (x, y, fx, fy)
    for y in range(24)
    for x in range(24)
    if x0 <= x <= x1 and y0 <= y <= y1 and cells[y][x] in floor
    for fx, fy in ((90, 90), (166, 166))
]
poses = [
    (x * 256 + fx, y * 256 + fy, t * 16 + (fx > 128) * 8, floor[cells[y][x]] + 41)
    for x, y, fx, fy in spots
    for t in range(16)
]
sym = {
    m[2]: int(m[1], 16)
    for m in re.finditer(r"al (\w+) \.(\w+)", open(f"{build}/longshot.lbl").read())
}
names = "px py theta eye frame_begin frame_done frozen start_over nmi irq nmi_end split_end wait_end upload_end".split()
lua = (
    "SYM={"
    + ",".join(f"{n}={sym[n]}" for n in names)
    + "}\nPOSES={"
    + ",".join("{%d,%d,%d,%d}" % p for p in poses)
    + "}\n"
)
text = open(f"{root}/tests/parity.lua").read()
cut = text.index("  local nt, ex = {}, {}")
end = text.index("end)\nlocal frames")
text = text[:cut] + '  print("POSE " .. i .. " " .. cost)\n' + text[end:]
open(f"{build}/survey.lua", "w").write(lua + text.replace("4000", str(len(poses) * 12)))
run = subprocess.run(
    [
        f"{root}/project-data/tools/mesen/Mesen",
        "--testrunner",
        "--timeout=3000",
        f"{build}/longshot.nes",
        f"{build}/survey.lua",
    ],
    capture_output=True,
    text=True,
    timeout=3000,
)
got = {
    int(l.split()[1]) - 1: int(l.split()[2])
    for l in run.stdout.splitlines()
    if l.startswith("POSE")
}
worst = {}
for i, c in got.items():
    k = poses[i][0] >> 8, poses[i][1] >> 8
    worst[k] = max(worst.get(k, 0), c)
for y in range(24):
    print("".join(f"{worst[x, y] / 1000:4.0f}" if (x, y) in worst else "   ." for x in range(24)))
c = sorted(got.values())
over = [v for v in c if v > BUDGET]
print(
    f"{len(c)} of {len(poses)} views timed. median {c[len(c) // 2]}, "
    f"95th percentile {c[len(c) * 95 // 100]}, worst {c[-1]}; "
    f"over {BUDGET}: {len(over)} ({100 * len(over) / len(c):.1f}%)"
)
top = sorted(got, key=lambda i: -got[i])[:6]
print(
    "slowest:",
    ", ".join(
        "%.2f %.2f %d %d = %d"
        % (poses[i][0] / 256, poses[i][1] / 256, poses[i][2], poses[i][3], got[i])
        for i in top
    ),
)

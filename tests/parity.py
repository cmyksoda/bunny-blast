#!/usr/bin/env python3
"""Checks that the ROM draws exactly what the simulator draws, and how long each view takes. With "still",
every view first gets all the borrowed columns it can have, then has two pictures to put them right."""

import os, re, subprocess, sys

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
build = os.path.abspath(os.environ.get("OUT") or f"{root}/project-data/build")
subprocess.run(
    [
        f"{root}/project-data/target/release/bake",
        "expect",
        os.environ.get("LEVEL") or f"{root}/levels/bunny-castle.txt",
        f"{build}/expect.txt",
    ],
    check=True,
    stdout=subprocess.DEVNULL,
)
want = [l.split(" ", 6) for l in open(f"{build}/expect.txt")]
sym = {
    m[2]: int(m[1], 16)
    for m in re.finditer(r"al (\w+) \.(\w+)", open(f"{build}/longshot.lbl").read())
}
names = "px py theta eye frame_begin frame_done nmi irq frozen start_over nmi_end top_end split_end below_end wait_end upload_end posed ticks ready odd_column".split()
lua = "SYM = {" + ",".join(f"{n}={sym[n]}" for n in names) + "}\n"
lua += f"STILL = {str('still' in sys.argv).lower()}\n"
lua += "POSES = {" + ",".join("{%s}" % ",".join(w[:4]) for w in want) + "}\n"
open(f"{build}/parity.lua", "w").write(lua + open(f"{root}/tests/parity.lua").read())
run = subprocess.run(
    [
        f"{root}/project-data/tools/mesen/Mesen",
        "--testrunner",
        f"{build}/longshot.nes",
        f"{build}/parity.lua",
    ],
    capture_output=True,
    text=True,
    timeout=600,
)
got = [l.split() for l in run.stdout.splitlines() if l.startswith("POSE")]
if len(got) < len(want):
    print(
        "only", len(got), "of", len(want), "poses came back:", run.stdout[-600:], run.stderr[-600:]
    )
bad, costs = 0, []
for g in got:
    w = want[int(g[1]) - 1]
    miss = [
        i
        for i in range(640)
        if 2 <= i % 32 < 30
        and g[4][i * 2 : i * 2 + 2] != w[4][i * 2 : i * 2 + 2]
        or g[5][i * 2 : i * 2 + 2] != w[5][i * 2 : i * 2 + 2]
    ]
    costs.append((int(g[3]), int(g[1]) - 1))
    if miss:
        bad += 1
        if "-c" in sys.argv and bad <= 10:
            cols = {}
            for i in miss:
                cols.setdefault(i % 32, []).append(i // 32)
            print(
                f"pose {int(g[1]) - 1}",
                w[:4],
                {c: (r[0], r[-1], len(r)) for c, r in sorted(cols.items())},
            )
            for i in miss[:3]:
                print(
                    "   row",
                    i // 32,
                    "col",
                    i % 32,
                    "got",
                    g[4][i * 2 : i * 2 + 2],
                    g[5][i * 2 : i * 2 + 2],
                    "want",
                    w[4][i * 2 : i * 2 + 2],
                    w[5][i * 2 : i * 2 + 2],
                )
        elif bad <= 6:
            print(
                f"pose {int(g[1]) - 1}: {len(miss)} tiles differ, first at row {miss[0] // 32} column {miss[0] % 32}"
            )
    if "-v" in sys.argv:
        print(int(g[1]) - 1, g[3])
costs.sort()
print(
    f"{len(got) - bad}/{len(want)} poses match. "
    f"Render cycles: median {costs[len(costs) // 2][0]}, worst {costs[-1][0]} (pose {costs[-1][1]})"
)
sys.exit(bool(bad) or len(got) < len(want))

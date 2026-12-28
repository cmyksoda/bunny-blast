#!/usr/bin/env python3
"""Plays the same buttons in Mesen and in the play page's emulator and compares the pictures, pixel by pixel.
Colors are matched up first, since each emulator has its own palette. Needs node."""

import collections, json, os, subprocess, sys

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
build = os.path.abspath(os.environ.get("OUT") or f"{root}/project-data/build")
EVERY = 7
# video frames, buttons: title, the first room, through the door, an imp loved, then a long walk
# around
script = [
    (90, ""),
    (10, "start"),
    (60, ""),
    (18, "right"),
    (12, ""),
    (75, "up"),
    (45, ""),
    (60, "up"),
    (28, "right"),
    (30, ""),
    (6, "a"),
    (14, ""),
    (6, "a"),
    (60, ""),
    (70, "up"),
    (40, "left"),
    (80, "up"),
    (30, "b+right"),
    (50, "up+right"),
    (90, "up"),
    (40, "left"),
    (120, "up"),
    (60, "right"),
    (160, "up"),
]
held = [keys for n, keys in script for _ in range(n)]
bits = {"a": 1, "b": 2, "start": 8, "up": 16, "down": 32, "left": 64, "right": 128}

lua = (
    "HELD={"
    + ",".join("{" + ",".join(f"{k}=true" for k in h.split("+") if k) + "}" for h in held)
    + "}\n"
    + f"EVERY={EVERY}\n"
    + """
local n = 0
emu.addEventCallback(function() emu.setInput(HELD[n + 1] or {}, 0) end, emu.eventType.inputPolled)
emu.addEventCallback(function()
  n = n + 1
  if n % EVERY == 0 then
    local b, t = emu.getScreenBuffer(), {}
    for k = 1, #b do t[k] = string.format("%06x", b[k] & 0xFFFFFF) end
    print("F " .. n .. " " .. table.concat(t))
  end
  if n >= #HELD then emu.stop(0) end
end, emu.eventType.endFrame)
"""
)
open(f"{build}/agree.lua", "w").write(lua)
run = subprocess.Popen(
    [
        f"{root}/project-data/tools/mesen/Mesen",
        "--testrunner",
        "--timeout=600",
        f"{build}/longshot.nes",
        f"{build}/agree.lua",
    ],
    stdout=subprocess.PIPE,
    text=True,
)
mesen = {}
for l in run.stdout:
    if l.startswith("F "):
        _, n, px = l.split()
        mesen[int(n)] = bytes.fromhex(px)

js = """
const fs = require("fs"), [wasm, rom, held, late, out] = [process.argv[2], fs.readFileSync(process.argv[3]), JSON.parse(process.argv[4]), +process.argv[5], process.argv[6]];
const m = new WebAssembly.Module(fs.readFileSync(wasm)), imports = {};
for (const { module, name } of WebAssembly.Module.imports(m)) (imports[module] ??= {})[name] = () => 0;
const nes = new WebAssembly.Instance(m, imports).exports, at = nes.room(rom.length);
new Uint8Array(nes.memory.buffer).set(rom, at);
nes.load(at, rom.length, 48000);
const file = fs.openSync(out, "w");
for (let i = 0; i < held.length + 8; i++) {
  const p = nes.frame(held[i - late] || 0);
  fs.writeSync(file, new Uint8Array(nes.memory.buffer, p, 256 * 240 * 4));
}
"""
open(f"{build}/agree.js", "w").write(js)
masks = [sum(bits[k] for k in h.split("+") if k) for h in held]
SIZE = 256 * 240


def compare(late):
    """Pictures `late` frames after Mesen's: identical ones, pixels that differ, pictures compared."""
    out = f"{build}/agree.rgba"
    subprocess.run(
        [
            "node",
            f"{build}/agree.js",
            f"{build}/nes.wasm",
            f"{build}/longshot.nes",
            json.dumps(masks),
            str(late),
            out,
        ],
        check=True,
    )
    pairs, pics = collections.Counter(), []
    with open(out, "rb") as f:
        for n in sorted(mesen):
            f.seek((n - 1 + late) * SIZE * 4)
            theirs = f.read(SIZE * 4)
            a = [mesen[n][i : i + 3] for i in range(0, SIZE * 3, 3)]
            b = [theirs[i : i + 3] for i in range(0, SIZE * 4, 4)]
            c = collections.Counter(zip(a, b))
            pairs.update(c)
            pics.append((n, c))
    os.remove(out)
    match = {}
    for (a, b), _ in pairs.most_common():
        if a not in match and b not in match.values():
            match[a] = b
    off = [(n, sum(v for (a, b), v in c.items() if match.get(a) != b)) for n, c in pics]
    return sum(d == 0 for _, d in off), sum(d for _, d in off), off, len(match)


best = max(((late, *compare(late)) for late in range(-1, 4)), key=lambda r: (r[1], -r[2]))
late, same, wrong, off, colors = best
print(
    f"{same} of {len(off)} pictures identical, {100 * (1 - wrong / SIZE / len(off)):.3f}% of pixels "
    f"({colors} colors matched, {late} frames apart at power on)"
)
for n, d in [o for o in off if o[1]][:12]:
    print(f"  frame {n}: {d} pixels differ")
if off and "-v" in sys.argv:
    print("all differing frames:", [n for n, d in off if d])

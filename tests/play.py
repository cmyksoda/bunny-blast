#!/usr/bin/env python3
"""Plays the ROM with scripted buttons, films it, and reports the pace.
play.py out.mp4 "60 -" "10 start" "120 up" "40 up+left" "30 - 12.5 9.5 192" ...
Each step: video frames, buttons, and optionally a spot to start from (cells, 0-255),
then any values to set ("60 - 12.5 9.5 192 grumpy=1"). FPS=60 films every video frame."""

import os, re, subprocess, sys

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
build = os.path.abspath(os.environ.get("OUT") or f"{root}/project-data/build")
rate = int(os.environ.get("FPS", 20))
out, script = sys.argv[1], [a.split() for a in sys.argv[2:]]
sym = {
    m[2]: int(m[1], 16)
    for m in re.finditer(r"al (\w+) \.(\w+)", open(f"{build}/longshot.lbl").read())
}
names = "late_column irq_upload px py theta hearts stars grumpy over frame_begin picture_on".split()


def step(n, keys, *rest):
    at, pokes = [r for r in rest if "=" not in r], [r.split("=") for r in rest if "=" in r]
    return "{%s,{%s},{%s},{%s}}" % (
        n,
        ",".join(f"{b}=true" for b in keys.split("+") if b != "-"),
        ",".join(at),
        ",".join(f"[{sym[k]}]={v}" for k, v in pokes),
    )


lua = (
    f"EVERY={60 // rate}\n"
    + "SYM={"
    + ",".join(f"{n}={sym[n]}" for n in names)
    + "}\nSCRIPT={"
    + ",".join(step(*a) for a in script)
    + "}\n"
)
lua += """
local mem = emu.memType.nesDebug
local step, left, n, last, copies, pace, worst = 1, SCRIPT[1][1], 0, nil, 0, {}, 0
local function on(name, f) emu.addMemoryCallback(f, emu.callbackType.exec, SYM[name], SYM[name], emu.cpuType.nes) end
emu.addEventCallback(function() if SCRIPT[step] then emu.setInput(SCRIPT[step][2], 0) end end, emu.eventType.inputPolled)
local lines = {}
on("picture_on", function() local l = emu.getState()["ppu.scanline"] lines[l] = (lines[l] or 0) + 1 end)
on("late_column", function() copies = copies + 1 end)
on("irq_upload", function()
  if last then
    local d = n - last pace[d] = (pace[d] or 0) + 1
    if d > 3 then print(string.format("S slow: %d frames at %.2f %.2f facing %d", d, emu.read(SYM.px + 1, mem) + emu.read(SYM.px, mem) / 256, emu.read(SYM.py + 1, mem) + emu.read(SYM.py, mem) / 256, emu.read(SYM.theta, mem))) end
  end
  last = n
end)
emu.addEventCallback(function()
  n, left = n + 1, left - 1
  if n % EVERY == 0 then
    local b, t = emu.getScreenBuffer(), {}
    for k = 1, #b do t[k] = string.format("%06x", b[k] & 0xFFFFFF) end
    print("F " .. table.concat(t))
  end
  if left == 0 then
    local r = function(a) return emu.read(a, mem) end
    print(string.format("S step %d: at %.2f %.2f facing %d, hearts %d, stars %d, grumpy %d, over %d", step,
      r(SYM.px + 1) + r(SYM.px) / 256, r(SYM.py + 1) + r(SYM.py) / 256, r(SYM.theta), r(SYM.hearts), r(SYM.stars), r(SYM.grumpy), r(SYM.over)))
    step = step + 1
    if not SCRIPT[step] then
      local t, total = {}, 0
      for k, v in pairs(pace) do t[#t + 1] = v .. " pictures in " .. k .. " frames" total = total + v end
      print("S pace: " .. table.concat(t, ", ") .. "; " .. copies .. " columns copied")
      local t = {}
      for k, v in pairs(lines) do t[#t + 1] = "line " .. k .. " x" .. v end
      print("S picture back on at (must be before 261): " .. table.concat(t, ", "))
      emu.stop(0) return
    end
    left = SCRIPT[step][1]
    local at = SCRIPT[step][3]
    if at[1] then
      emu.write(SYM.px, math.floor(at[1] * 256) & 255, mem) emu.write(SYM.px + 1, math.floor(at[1]), mem)
      emu.write(SYM.py, math.floor(at[2] * 256) & 255, mem) emu.write(SYM.py + 1, math.floor(at[2]), mem)
      emu.write(SYM.theta, at[3], mem)
    end
    for a, v in pairs(SCRIPT[step][4]) do emu.write(a, v, mem) end
  end
end, emu.eventType.endFrame)
"""
open(f"{build}/play.lua", "w").write(lua)
p = subprocess.Popen(
    [
        f"{root}/project-data/tools/mesen/Mesen",
        "--testrunner",
        "--timeout=900",
        f"{build}/longshot.nes",
        f"{build}/play.lua",
    ],
    stdout=subprocess.PIPE,
    text=True,
)
enc = subprocess.Popen(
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
        "256x240",
        "-r",
        str(rate),
        "-i",
        "-",
        "-vf",
        "scale=768:720:flags=neighbor",
        "-c:v",
        "libx264",
        "-crf",
        "14",
        "-preset",
        "fast",
        "-pix_fmt",
        "yuv420p",
        out,
    ],
    stdin=subprocess.PIPE,
)
for l in p.stdout:
    if l.startswith("F "):
        enc.stdin.write(bytes.fromhex(l[2:].strip()))
    elif l.startswith("S ") and "step 1:" not in l and "step 2:" not in l:
        print(l[2:].strip())
enc.stdin.close()
enc.wait()
p.wait()

#!/usr/bin/env python3
"""Runs with the late-column rule on and counts video frames per picture: pace.py x y theta eye [...]"""
import os, re, subprocess, sys
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
build = f"{root}/project-data/build"
args = [float(a) for a in sys.argv[1:]]
poses = [(int(args[i] * 256), int(args[i+1] * 256), int(args[i+2]), int(args[i+3])) for i in range(0, len(args), 4)]
burn = int(os.environ.get("BURN", 7000))           # cycles to stand in for the rest of the game
sym = {m[2]: int(m[1], 16) for m in re.finditer(r"al (\w+) \.(\w+)", open(f"{build}/longshot.lbl").read())}
names = "px py theta eye frame_begin late_column irq_upload upload_nt game_tick".split()
lua = "SYM={" + ",".join(f"{n}={sym[n]}" for n in names) + "}\nPOSES={" + ",".join("{%d,%d,%d,%d}" % p for p in poses) + "}\n" + f"BURN={burn}\n"
lua += """
local mem, i, copies, frames, last, n, seen, total = emu.memType.nesDebug, 1, 0, 0, nil, 0, {}, 0
local function on(name, f) emu.addMemoryCallback(f, emu.callbackType.exec, SYM[name], SYM[name], emu.cpuType.nes) end
local skip = 0
on("frame_begin", function()
  local p = POSES[i]
  emu.write(SYM.px, p[1] & 255, mem) emu.write(SYM.px + 1, p[1] >> 8, mem)
  emu.write(SYM.py, p[2] & 255, mem) emu.write(SYM.py + 1, p[2] >> 8, mem)
  emu.write(SYM.theta, p[3], mem) emu.write(SYM.eye, p[4], mem)
end)
on("late_column", function() copies = copies + 1 end)
emu.addEventCallback(function() frames = frames + 1 end, emu.eventType.endFrame)
on("irq_upload", function()
  if last then
    n = n + 1
    if n > 3 then local d = frames - last seen[d] = (seen[d] or 0) + 1 total = total + copies end
  end
  last, copies = frames, 0
  if n == 43 then
    local t = {}
    for k, v in pairs(seen) do t[#t + 1] = v .. " pictures took " .. k .. " frames" end
    print("PACE " .. i .. ": " .. table.concat(t, ", ") .. "; columns copied per picture: " .. total / 40)
    i, n, seen, total, last = i + 1, 0, {}, 0, nil
    if i > #POSES then emu.stop(0) end
  end
end)
"""
open(f"{build}/pace.lua", "w").write(lua)
run = subprocess.run([f"{root}/project-data/tools/mesen/Mesen", "--testrunner", "--timeout=300", f"{build}/longshot.nes", f"{build}/pace.lua"], capture_output=True, text=True, timeout=400)
for l in run.stdout.splitlines():
    if l.startswith("PACE"): print(l)

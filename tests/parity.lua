-- Renders each pose on the console and prints the compose buffer and its cost.
-- POSES and SYM are filled in by parity.py.
local mem = emu.memType.nesDebug
local i, t0, intr, enter = 0, nil, 0, nil
local take = 3                    -- pictures of a view so far; only STILL takes more than one
local function now() return emu.getState()["cpu.cycleCount"] end
local function on(name, f) emu.addMemoryCallback(f, emu.callbackType.exec, SYM[name], SYM[name], emu.cpuType.nes) end

on("frame_begin", function()
  if not STILL or take == 3 then
    i, take = i + 1, 0
    emu.write(SYM.posed, 0, mem)
  end
  take = take + 1
  emu.write(SYM.drift, 0, mem) emu.write(SYM.beat, 0, mem)   -- the water holds still
  local p = POSES[i]
  if not p then emu.stop(0) return end
  emu.write(SYM.px, p[1] & 255, mem) emu.write(SYM.px + 1, p[1] >> 8, mem)
  emu.write(SYM.py, p[2] & 255, mem) emu.write(SYM.py + 1, p[2] >> 8, mem)
  emu.write(SYM.theta, p[3], mem) emu.write(SYM.eye, p[4], mem)
  t0, intr = now(), 0
end)
if not STILL then on("start_over", function() emu.write(SYM.frozen, 1, mem) end) end
on("odd_column", function()
  if STILL and take == 1 then emu.write(SYM.ticks, 13, mem) emu.write(SYM.ready, 0, mem) end
end)
if STILL then
  local n = 0
  emu.addEventCallback(function() n = n + 1 emu.setInput({start = n > 60 and n < 66}, 0) end, emu.eventType.inputPolled)
end
on("nmi", function() enter = now() end)
on("irq", function() enter = now() end)
local function leave() if enter then intr = intr + now() - enter + 13 enter = nil end end
on("nmi_end", leave) on("split_end", leave) on("wait_end", leave) on("upload_end", leave)
on("frame_done", function()
  if not t0 then return end
  local total = now() - t0
  t0 = nil                        -- the wait loop starts at the same address
  if STILL and take < 3 then return end
  local cost = total - intr
  local nt, ex = {}, {}
  for r = 0, 19 do for c = 0, 31 do
    nt[#nt + 1] = string.format("%02x", emu.read(0x6000 + r * 256 + c, mem))
    ex[#ex + 1] = string.format("%02x", emu.read(0x6020 + r * 256 + c, mem))
  end end
  print(string.format("POSE %d %d %d %s %s", i, total, cost, table.concat(nt), table.concat(ex)))
end)
local frames = 0
emu.addEventCallback(function() frames = frames + 1 if frames > 4000 then print("TIMEOUT") emu.stop(2) end end, emu.eventType.endFrame)

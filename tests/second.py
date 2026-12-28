#!/usr/bin/env python3
"""Plays the ROM in a second emulator (any libretro NES core) with scripted buttons, films it with sound.
second.py CORE.so out.mp4 "90 -" "10 start" "120 up" "60 - 12.5 9.5 192 grumpy=1 xhi+3=11" ...
Steps are play.py's; name+N reaches into a list. Counts video frames that show a picture in another way
than the frame before did: a split on the wrong line, for example."""

import ctypes as C, os, re, subprocess, sys, wave

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
build = os.environ.get("OUT") or f"{root}/project-data/build"
rom = f"{build}/longshot.nes"
sym = {
    m[2]: int(m[1], 16)
    for m in re.finditer(r"al (\w+) \.(\w+)", open(f"{build}/longshot.lbl").read())
}
core, out, script = (
    C.CDLL(os.path.abspath(sys.argv[1])),
    sys.argv[2],
    [a.split() for a in sys.argv[3:]],
)
BUTTONS = {"b": 0, "select": 2, "start": 3, "up": 4, "down": 5, "left": 6, "right": 7, "a": 8}
XRGB8888, SET_PIXEL_FORMAT, GET_DIRECTORIES = 1, 10, (9, 31)


class Game(C.Structure):
    _fields_ = [
        ("path", C.c_char_p),
        ("data", C.c_void_p),
        ("size", C.c_size_t),
        ("meta", C.c_char_p),
    ]


held, frame, sound, pixel = set(), [b"", 0, 0], bytearray(), [0]
folder = C.create_string_buffer(f"{root}/project-data/tools".encode())


@C.CFUNCTYPE(C.c_bool, C.c_uint, C.c_void_p)
def environment(command, data):
    if command == SET_PIXEL_FORMAT:
        pixel[0] = C.cast(data, C.POINTER(C.c_int))[0]
        return True
    if command in GET_DIRECTORIES:
        C.cast(data, C.POINTER(C.c_char_p))[0] = C.cast(folder, C.c_char_p)
        return True
    return False


@C.CFUNCTYPE(None, C.c_void_p, C.c_uint, C.c_uint, C.c_size_t)
def video(data, w, h, pitch):
    if data:
        size = 4 if pixel[0] == XRGB8888 else 2
        raw = C.string_at(data, pitch * h)
        frame[:] = b"".join(raw[y * pitch : y * pitch + w * size] for y in range(h)), w, h


@C.CFUNCTYPE(None, C.c_int16, C.c_int16)
def sample(l, r):
    sound.extend(l.to_bytes(2, "little", signed=True))


@C.CFUNCTYPE(C.c_size_t, C.POINTER(C.c_int16), C.c_size_t)
def samples(data, n):
    raw = C.string_at(data, n * 4)
    for i in range(0, n * 4, 4):
        sound.extend(raw[i : i + 2])
    return n


@C.CFUNCTYPE(None)
def poll():
    pass


@C.CFUNCTYPE(C.c_int16, C.c_uint, C.c_uint, C.c_uint, C.c_uint)
def button(port, device, index, which):
    return int(port == 0 and which in held)


core.retro_set_environment(environment)
core.retro_set_video_refresh(video)
core.retro_set_audio_sample(sample)
core.retro_set_audio_sample_batch(samples)
core.retro_set_input_poll(poll)
core.retro_set_input_state(button)
core.retro_init()
data = open(rom, "rb").read()
if not core.retro_load_game(
    C.byref(Game(rom.encode(), C.cast(C.c_char_p(data), C.c_void_p), len(data), None))
):
    sys.exit("the core refused the ROM")
av = (C.c_uint8 * 40)()
core.retro_get_system_av_info(av)
fps, rate = (C.c_double * 2).from_buffer(av, 24)

SYSTEM_RAM = 2
core.retro_get_memory_data.restype = C.POINTER(C.c_uint8)


def poke(name, value):
    name, _, n = name.partition("+")
    core.retro_get_memory_data(SYSTEM_RAM)[sym[name] + int(n or 0)] = value


enc = None
before, torn, pictures = (None, b""), 0, 0
for frames, keys, *rest in script:
    at = [float(r) for r in rest if "=" not in r]
    if at:
        for name, v in zip(("px", "py"), at):
            poke(name, int(v * 256) & 255), poke(name + "+1", int(v))
        poke("theta", int(at[2]))
    for r in rest:
        if "=" in r:
            poke(r.split("=")[0], int(r.split("=")[1]))
    held.clear()
    held.update(BUTTONS[k] for k in keys.split("+") if k != "-")
    for _ in range(int(frames)):
        core.retro_run()
        pic, w, h = frame
        now = core.retro_get_memory_data(SYSTEM_RAM)[sym["lastup"]], pic
        torn += now[0] == before[0] and now[1] != before[1]
        pictures += now[0] != before[0]
        before = now
        if enc is None and pic:
            enc = subprocess.Popen(
                [
                    "ffmpeg",
                    "-v",
                    "error",
                    "-y",
                    "-f",
                    "rawvideo",
                    "-pix_fmt",
                    "bgr0" if pixel[0] == XRGB8888 else "rgb565le",
                    "-s",
                    f"{w}x{h}",
                    "-r",
                    str(fps),
                    "-i",
                    "-",
                    "-vf",
                    f"scale={w * 3}:{h * 3}:flags=neighbor",
                    "-c:v",
                    "libx264",
                    "-crf",
                    "14",
                    "-preset",
                    "fast",
                    "-pix_fmt",
                    "yuv420p",
                    out + ".silent.mp4",
                ],
                stdin=subprocess.PIPE,
            )
        if enc:
            enc.stdin.write(pic)
enc.stdin.close()
enc.wait()
wav = os.path.splitext(out)[0] + ".wav"
with wave.open(wav, "wb") as f:
    f.setnchannels(1), f.setsampwidth(2), f.setframerate(round(rate))
    f.writeframes(bytes(sound))
subprocess.run(
    [
        "ffmpeg",
        "-v",
        "error",
        "-y",
        "-i",
        out + ".silent.mp4",
        "-i",
        wav,
        "-c:v",
        "copy",
        "-c:a",
        "aac",
        "-b:a",
        "160k",
        out,
    ],
    check=True,
)
os.remove(out + ".silent.mp4")
print(
    f"{w}x{h} at {fps:.2f} frames a second, {len(sound) // 2 / rate:.1f} s of sound at {rate:.0f} Hz"
)
print(f"{pictures} pictures, and {torn} video frames that don't look like the one before")

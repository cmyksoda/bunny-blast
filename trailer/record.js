// Plays the game with button presses alone and records clips: record.js OUTPUT-FOLDER [clip ...]
// A robot reads where the player is and decides what to press. Nothing in the game is changed.
const fs = require("fs"),
  { spawn } = require("child_process"),
  path = require("path");
const root = path.dirname(__dirname),
  build = `${root}/project-data/build`,
  out = process.argv[2];
const rom = fs.readFileSync(`${build}/longshot.nes`),
  level = fs.readFileSync(`${root}/levels/bunny-parlor.txt`, "utf8");
const sym = {};
for (const m of fs.readFileSync(`${build}/longshot.lbl`, "utf8").matchAll(/al (\w+) \.(\w+)/g))
  sym[m[2]] = parseInt(m[1], 16);
const wasm = new WebAssembly.Module(fs.readFileSync(`${build}/nes.wasm`));
const A = 1,
  B = 2,
  START = 8,
  UP = 16,
  DOWN = 32,
  LEFT = 64,
  RIGHT = 128,
  RATE = 48000;

function console_(data) {
  const imports = {};
  for (const { module, name } of WebAssembly.Module.imports(wasm))
    (imports[module] ??= {})[name] = () => 0;
  const nes = new WebAssembly.Instance(wasm, imports).exports,
    at = nes.room(data.length);
  new Uint8Array(nes.memory.buffer).set(data, at);
  if (!nes.load(at, data.length, RATE)) throw new Error("the emulator refused the ROM");
  return nes;
}

// The same cartridge with rests for music, so the sound effects can be recorded on their own
function quiet() {
  const text = fs.readFileSync(`${build}/longshot.lbl`, "utf8"),
    copy = Buffer.from(rom);
  const at = 16 + 90 * 8192 + (parseInt(text.match(/al (\w+) \.patterns\b/)[1], 16) & 0x1fff);
  copy.fill(0, at, at + 6 * 256);
  return copy;
}

class Play {
  constructor() {
    this.nes = console_(rom);
    this.keys = [];
    this.film = null;
    this.run(90);
    this.run(10, START);
    this.run(40);
    const m = new Uint8Array(this.nes.memory.buffer),
      [x, y, angle] = level
        .match(/^start (.*)$/m)[1]
        .split(" ")
        .map(Number),
      is = [
        ["px", (x * 256) & 255],
        ["px", x | 0, 1],
        ["py", (y * 256) & 255],
        ["py", y | 0, 1],
        ["theta", angle],
        ["hearts", 50],
        ["stars", 40],
        ["grumpy", level.match(/^thing imp/gm).length],
      ];
    this.ram = m.findIndex((_, i) => is.every(([n, v, k = 0]) => m[i + sym[n] + k] === v));
    if (this.ram < 0) throw new Error("the game's memory wasn't found");
  }
  byte(name, k = 0) {
    return new Uint8Array(this.nes.memory.buffer)[this.ram + sym[name] + k];
  }
  word(lo, hi, k) {
    return (this.byte(lo, k) + 256 * this.byte(hi, k)) / 256;
  }
  get x() {
    return this.byte("px") / 256 + this.byte("px", 1);
  }
  get y() {
    return this.byte("py") / 256 + this.byte("py", 1);
  }
  get angle() {
    return this.byte("theta");
  }
  run(n, held = 0) {
    for (let i = 0; i < n; i++) {
      const at = this.nes.frame(held);
      if (this.film) {
        this.film.write(Buffer.from(new Uint8Array(this.nes.memory.buffer, at, 256 * 240 * 4)));
        this.filmed++;
      }
      this.keys.push(held);
    }
  }
  off(angle) {
    return ((angle - this.angle + 128 + 512) % 256) - 128;
  }
  toward(x, y) {
    return (Math.atan2(y - this.y, x - this.x) * 128) / Math.PI;
  }
  face(angle, held = 0, slack = 7) {
    for (let i = 0; i < 400 && Math.abs(this.off(angle)) > slack; i++)
      this.run(1, held | (this.off(angle) > 0 ? RIGHT : LEFT));
  }
  go(...way) {
    for (const [x, y, near = 0.35] of way) {
      // Pictures of somebody stuck in a corner would fill the memory.
      for (let i = 0; Math.hypot(x - this.x, y - this.y) > near; i++) {
        if (i === 900)
          throw new Error(
            `stuck at ${this.x.toFixed(2)} ${this.y.toFixed(2)} on the way to ${x} ${y}`,
          );
        const o = this.off(this.toward(x, y));
        this.run(1, (Math.abs(o) < 44 ? UP : 0) | (o > 7 ? RIGHT : o < -7 ? LEFT : 0));
      }
    }
  }
  imps() {
    return [...Array(20).keys()]
      .filter(
        (i) => this.byte("kind", i) === 1 && this.byte("love", i) > 0 && this.byte("love", i) < 9,
      )
      .map((i) => ({ i, x: this.word("xlo", "xhi", i), y: this.word("ylo", "yhi", i) }))
      .map((t) => ({
        ...t,
        far: Math.hypot(t.x - this.x, t.y - this.y),
        seen: this.byte("seen", t.i),
      }))
      .sort((a, b) => b.seen - a.seen || a.far - b.far);
  }
  // Sends love to the nearest imp until it smiles; false if there's none, or it never comes into
  // view
  love(reach = 5, wait = 8) {
    const [t] = this.imps();
    if (!t || t.far > reach) return false;
    for (let n = 0; n < 16; n++) {
      const now = this.imps().find((o) => o.i === t.i);
      if (!now) return true;
      this.face(this.toward(now.x, now.y), 0, 4);
      const aimed = this.byte("target") < 128;
      this.run(5, aimed ? A : 0);
      this.run(wait);
    }
    return false;
  }
  // Loves everyone within reach, looking around once more when nobody seems left
  clear(reach) {
    for (let calm = 0; calm < 2;) calm = this.love(reach) ? 0 : calm + 1;
  }
  shoot(name) {
    this.from = this.keys.length;
    this.filmed = 0;
    this.enc = spawn(
      "ffmpeg",
      [
        "-v",
        "error",
        "-y",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgba",
        "-s",
        "256x240",
        "-r",
        "60",
        "-i",
        "-",
        "-c:v",
        "ffv1",
        "-pix_fmt",
        "bgr0",
        `${out}/${name}.mkv`,
      ],
      { stdio: ["pipe", "inherit", "inherit"] },
    );
    this.film = this.enc.stdin;
    this.name = name;
  }
  // The title's song (0) or the level's (1), from its first note
  async listen(name, frames, level) {
    const nes = console_(rom),
      sound = [];
    let last = -1;
    const step = (held) => {
      nes.frame(held);
      const m = new Uint8Array(nes.memory.buffer);
      const place = m[this.ram + sym.sorder] * 64 + m[this.ram + sym.srow];
      const starts = place === 64 && last !== 64; // patterns count from 1 while they play
      last = place;
      return starts;
    };
    if (level) for (let i = 0; i < 90; i++) step(0);
    let n = 0;
    while (!step(level && n < 10 ? START : 0) && n++ < 200);
    for (let i = 0; i < frames; i++) {
      sound.push(
        Buffer.from(
          new Float32Array(nes.memory.buffer, nes.sound(), nes.sound_len()).slice().buffer,
        ),
      );
      nes.frame(0);
    }
    fs.writeFileSync(`${out}/${name}.f32`, Buffer.concat(sound));
    console.log(
      `${name}: ${n} frames until the first note, ${(Buffer.concat(sound).length / 4 / frames).toFixed(2)} samples a frame`,
    );
  }
  async cut() {
    this.film.end();
    this.film = null;
    await new Promise((r) => this.enc.on("close", r));
    const nes = console_(quiet()),
      sound = [];
    this.keys.forEach((k, i) => {
      nes.frame(k);
      if (i >= this.from)
        sound.push(
          Buffer.from(
            new Float32Array(nes.memory.buffer, nes.sound(), nes.sound_len()).slice().buffer,
          ),
        );
    });
    fs.writeFileSync(`${out}/${this.name}.f32`, Buffer.concat(sound));
    console.log(
      `${this.name}: ${(this.filmed / 60).toFixed(1)} s, to ${this.x.toFixed(2)} ${this.y.toFixed(2)} facing ${this.angle}, hearts ${this.byte("hearts")}, stars ${this.byte("stars")}, grumpy ${this.byte("grumpy")}`,
    );
  }
}
module.exports = { Play, A, B, START, UP, DOWN, LEFT, RIGHT, RATE, console_, rom };
if (require.main === module) {
  const clips = require("./clips.js"),
    wanted = process.argv.slice(3);
  (async () => {
    for (const [name, clip] of Object.entries(clips))
      if (!wanted.length || wanted.includes(name)) await clip(new Play(), name);
  })();
}

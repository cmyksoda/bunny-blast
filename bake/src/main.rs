mod emit;
mod geom;
mod map;
mod nes;
mod paint;
mod rom;
mod sim;
mod vq;

use geom::{COLS, ROWS};
use sim::Pose;

/// Draws one 8x8 tile the way the PPU would.
fn blit(rom: &rom::Rom, bank: usize, nt: u8, pal: usize, buf: &mut [u8], stride: usize, x0: usize, y0: usize, zoom: usize) {
    let at = bank * 4096 + nt as usize * 16;
    for i in 0..64 {
        let (x, y) = (i % 8, i / 8);
        let bit = |plane: usize| rom.chr[at + plane * 8 + y] >> (7 - x) & 1;
        let rgb = nes::RGB[nes::BG[pal][(bit(0) + bit(1) * 2) as usize] as usize];
        for z in 0..zoom * zoom {
            let (px, py) = (x0 + x * zoom + z % zoom, y0 + y * zoom + z / zoom);
            buf[(py * stride + px) * 3..][..3].copy_from_slice(&rgb);
        }
    }
}

fn sheet(rom: &rom::Rom, path: &str, poses: &[Pose], across: usize, zoom: usize) {
    let map = map::Map::demo();
    let (w, h) = (COLS * 8 * zoom + 8, ROWS * 8 * zoom + 8);
    let (sw, sh) = (w * across, h * poses.len().div_ceil(across));
    let mut buf = vec![40u8; sw * sh * 3];
    for (i, p) in poses.iter().enumerate() {
        let f = sim::render(rom, &map, *p);
        println!("{i}: {:?}", f.stats);
        for at in 0..COLS * ROWS {
            let (r, c) = (at / COLS, at % COLS);
            let bank = (f.ex[at] & 63) as usize + if r >= ROWS / 2 { 64 } else { 0 };
            blit(rom, bank, f.nt[at], (f.ex[at] >> 6) as usize, &mut buf, sw,
                 (i % across) * w + 4 + c * 8 * zoom, (i / across) * h + 4 + r * 8 * zoom, zoom);
        }
    }
    nes::write_png(path, sw, sh, &buf);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let p = |x: f64, y: f64, theta: u8, eye: i32| Pose { x: (x * 256.0) as i32, y: (y * 256.0) as i32, theta, eye };
    let mut poses = vec![
        p(1.5, 7.8, 0, 73), p(5.5, 8.0, 0, 73), p(8.6, 8.0, 250, 73),
        p(9.5, 2.5, 38, 73), p(14.5, 7.3, 200, 49), p(16.5, 11.6, 180, 73),
        p(5.5, 1.5, 80, 73), p(5.5, 16.8, 8, 73), p(1.7, 11.6, 50, 73),
    ];
    let rom = rom::build();
    println!("{}", rom.report);
    match args.get(1).map(String::as_str) {
        Some("look") => {
            sheet(&rom, &args[2], &poses, 3, 2);
        }
        // Poses and the picture each should give, for tests/parity.py
        Some("expect") => {
            let map = map::Map::demo();
            let mut seed = 7u32;
            let mut rnd = |n: u32| { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); (seed >> 8) % n };
            while poses.len() < 60 {
                let (x, y) = (rnd(24 * 256) as i32, rnd(20 * 256) as i32);
                let s = map.sector(map.at(x >> 8, y >> 8));
                if !s.solid { poses.push(Pose { x, y, theta: rnd(256) as u8, eye: s.floor + 38 + rnd(7) as i32 }); }
            }
            let mut out = String::new();
            for q in &poses {
                let f = sim::render(&rom, &map, *q);
                let hex = |d: &[u8]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
                out += &format!("{} {} {} {} {} {} {:?}\n", q.x, q.y, q.theta, q.eye, hex(&f.nt), hex(&f.ex), f.stats);
            }
            std::fs::write(&args[2], out).unwrap();
        }
        Some("cart") => emit::write_all(&rom, &map::Map::demo(), std::path::Path::new(&args[2])),
        _ => eprintln!("usage: bake look out.png | bake cart DIR"),
    }
}

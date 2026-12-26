mod geom;
mod map;
mod nes;
mod paint;
mod sim;

use geom::{COLS, ROWS};
use sim::Pose;
use std::collections::HashMap;

fn draw(frame: &sim::Frame, cache: &mut HashMap<paint::Key, paint::Tile>, buf: &mut [u8], stride: usize, ox: usize, oy: usize, zoom: usize) {
    for r in 0..ROWS {
        for c in 0..COLS {
            let (key, pal) = frame.cells[r * COLS + c];
            let tile = cache.entry(key).or_insert_with(|| paint::paint_key(key));
            for i in 0..64 {
                let rgb = nes::RGB[nes::BG[pal as usize][tile[i] as usize] as usize];
                for zy in 0..zoom { for zx in 0..zoom {
                    let x = ox + (c * 8 + i % 8) * zoom + zx;
                    let y = oy + (r * 8 + i / 8) * zoom + zy;
                    buf[(y * stride + x) * 3..][..3].copy_from_slice(&rgb);
                } }
            }
        }
    }
}

fn sheet(path: &str, poses: &[Pose], across: usize, zoom: usize) {
    let map = map::Map::demo();
    let (w, h) = (COLS * 8 * zoom + 8, ROWS * 8 * zoom + 8);
    let (sw, sh) = (w * across, h * poses.len().div_ceil(across));
    let mut buf = vec![40u8; sw * sh * 3];
    let mut cache = HashMap::new();
    for (i, p) in poses.iter().enumerate() {
        let f = sim::render(&map, *p);
        println!("{i}: {:?} {:?}", p, f.stats);
        draw(&f, &mut cache, &mut buf, sw, (i % across) * w + 4, (i / across) * h + 4, zoom);
    }
    println!("unique tiles used: {}", cache.len());
    nes::write_png(path, sw, sh, &buf);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let p = |x: f64, y: f64, theta: u8, eye: i32| Pose { x: (x * 256.0) as i32, y: (y * 256.0) as i32, theta, eye };
    match args.get(1).map(String::as_str) {
        Some("look") => {
            let poses = [
                p(1.5, 7.8, 0, 73), p(5.5, 8.0, 0, 73), p(8.6, 8.0, 250, 73),
                p(9.5, 2.5, 38, 73), p(14.5, 7.3, 200, 49), p(16.5, 11.6, 180, 73),
                p(5.5, 1.5, 80, 73), p(5.5, 16.8, 8, 73), p(1.7, 11.6, 50, 73),
            ];
            sheet(&args[2], &poses, 3, 2);
        }
        Some("peek") => {
            let poses = [p(1.5, 7.8, 0, 73), p(5.5, 8.0, 0, 73), p(5.5, 1.5, 80, 73), p(8.6, 8.0, 250, 73)];
            sheet(&args[2], &poses, 2, 3);
        }
        _ => eprintln!("usage: bake look out.png"),
    }
}

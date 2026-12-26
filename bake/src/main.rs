mod art;
mod emit;
mod geom;
mod map;
mod music;
mod nes;
mod paint;
mod rom;
mod sim;
mod vq;

use geom::{COLS, ROWS};
use sim::Pose;

/// Draws one 8x8 tile the way the PPU would.
fn blit(
    rom: &rom::Rom,
    bank: usize,
    nt: u8,
    pal: usize,
    buf: &mut [u8],
    stride: usize,
    x0: usize,
    y0: usize,
    zoom: usize,
) {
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

fn sheet(rom: &rom::Rom, map: &map::Map, path: &str, poses: &[Pose], across: usize, zoom: usize) {
    let (w, h) = (COLS * 8 * zoom + 8, ROWS * 8 * zoom + 8);
    let (sw, sh) = (w * across, h * poses.len().div_ceil(across));
    let mut buf = vec![40u8; sw * sh * 3];
    for (i, p) in poses.iter().enumerate() {
        let f = sim::render(rom, map, *p);
        for at in 0..COLS * ROWS {
            let (r, c) = (at / COLS, at % COLS);
            let bank = (f.ex[at] & 63) as usize + if r >= ROWS / 2 { 64 } else { 0 };
            if f.ex[at] & 63 == rom::C_MISC as u8 {
                // The haze levels, then a blank tile, which is only added when the cartridge is
                // written.
                let t = rom.misc.get(f.nt[at] as usize).unwrap_or(&[0; 64]);
                for p in 0..64 * zoom * zoom {
                    let (x, y) = (p % (8 * zoom), p / (8 * zoom));
                    let rgb = nes::RGB[nes::BG[(f.ex[at] >> 6) as usize]
                        [t[y / zoom * 8 + x / zoom] as usize]
                        as usize];
                    let at = (((i / across) * h + 4 + r * 8 * zoom + y) * sw
                        + (i % across) * w
                        + 4
                        + c * 8 * zoom
                        + x)
                        * 3;
                    buf[at..at + 3].copy_from_slice(&rgb);
                }
                continue;
            }
            blit(
                rom,
                bank,
                f.nt[at],
                (f.ex[at] >> 6) as usize,
                &mut buf,
                sw,
                (i % across) * w + 4 + c * 8 * zoom,
                (i / across) * h + 4 + r * 8 * zoom,
                zoom,
            );
        }
    }
    nes::write_png(path, sw, sh, &buf);
}

/// Contact sheet of the title, status bar and sprites.
fn art_sheet(path: &str) {
    let (w, h, zoom) = (512, 480, 2);
    let mut buf = vec![90u8; w * h * 3 * zoom * zoom];
    let mut put = |x0: usize, y0: usize, tile: &paint::Tile, pal: [u8; 4], clear: bool| {
        for i in 0..64 {
            if clear && tile[i] == 0 {
                continue;
            }
            let rgb = nes::RGB[pal[tile[i] as usize] as usize];
            for z in 0..zoom * zoom {
                let (x, y) = ((x0 + i % 8) * zoom + z % zoom, (y0 + i / 8) * zoom + z / zoom);
                buf[(y * w * zoom + x) * 3..][..3].copy_from_slice(&rgb);
            }
        }
    };
    let (tiles, cells) = art::title();
    for (i, (n, pal)) in cells.iter().enumerate() {
        put(i % 32 * 8, i / 32 * 8, &tiles[*n as usize], nes::TITLE[*pal as usize], false);
    }
    let misc = art::misc(&[]);
    for (i, (n, pal)) in misc.screen.iter().enumerate() {
        put(256 + i % 32 * 8, i / 32 * 8, &misc.tiles[*n as usize], nes::BG[*pal as usize], false);
    }
    for mood in 0..4 {
        for q in 0..16 {
            put(
                290 + mood * 40 + q % 4 * 8,
                40 + q / 4 * 8,
                &misc.tiles[misc.faces as usize + mood * 16 + q],
                nes::BG[0],
                false,
            );
        }
    }
    let (tiles, list) = art::sprites();
    let (mut x, mut y) = (4, 250);
    for s in &list {
        if x + s.cols * 8 > 500 {
            x = 4;
            y += 52;
        }
        let pal = nes::SPRITES[if s.name.starts_with("imp") {
            0
        } else if s.name.starts_with("star") {
            3
        } else {
            1
        }];
        for c in 0..s.cols {
            for r in 0..s.rows * 2 {
                put(x + c * 8, y + r * 8, &tiles[(s.first + c * s.rows) * 2 + r], pal, true);
            }
        }
        x += s.cols * 8 + 6;
    }
    println!(
        "title {} tiles, misc {}, sprites {}",
        art::title().0.len(),
        misc.tiles.len(),
        tiles.len()
    );
    nes::write_png(path, w * zoom, h * zoom, &buf);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        return eprintln!(
            "usage: bake look|holes|depth|expect|cart LEVEL OUTPUT, or bake art|logo OUTPUT"
        );
    }
    if args[1] == "art" {
        return art_sheet(&args[2]);
    }
    if args[1] == "logo" {
        let (w, h, px) = art::logo_sheet(1130);
        return nes::write_png(&args[2], w, h, &px);
    }
    let map = map::Map::load(&args[2]);
    let rom = rom::build();
    println!("{}", rom.report);
    let out = args.get(3).map_or("", String::as_str);
    // Views spread over the open cells, repeatable from run to run.
    let views = |n: usize| {
        let mut seed = 7u32;
        let mut rnd = |n: u32| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) % n
        };
        let mut poses = vec![Pose {
            x: map.start.0,
            y: map.start.1,
            theta: map.start.2,
            eye: map.sector(map.sector_at(map.start.0, map.start.1)).floor + 41,
        }];
        while poses.len() < n {
            let (x, y) = (rnd(24 * 256) as i32, rnd(24 * 256) as i32);
            let s = map.sector(map.sector_at(x, y));
            if !s.solid && s.lift == 0 {
                poses.push(Pose { x, y, theta: rnd(256) as u8, eye: s.floor + 38 + rnd(7) as i32 });
            }
        }
        poses
    };
    match args[1].as_str() {
        // Views from everywhere, or from the given spots: x and y in cells, then the angle
        "look" => {
            let num = |s: &String| s.parse::<f64>().expect("a number");
            let mut poses: Vec<Pose> = args[4..]
                .chunks_exact(3)
                .map(|at| {
                    let (x, y) = ((num(&at[0]) * 256.0) as i32, (num(&at[1]) * 256.0) as i32);
                    let eye = map.sector(map.sector_at(x, y)).floor + 41;
                    Pose { x, y, theta: num(&at[2]) as u8, eye }
                })
                .collect();
            if poses.is_empty() {
                poses = views(12);
            }
            sheet(&rom, &map, out, &poses, 3, 2)
        }
        // Views of every open cell with tiles that nothing draws
        "holes" => {
            let mut views = 0;
            let mut bad = 0;
            for at in 0..24 * 24i32 {
                let (x, y) = (at % 24, at / 24);
                for (fx, fy) in [(20, 40), (90, 90), (128, 230), (166, 171), (236, 100)] {
                    let s = map.sector(map.sector_at(x * 256 + fx, y * 256 + fy));
                    if s.solid || s.lift != 0 {
                        continue;
                    }
                    for t in 0..32 {
                        let pose = Pose {
                            x: x * 256 + fx,
                            y: y * 256 + fy,
                            theta: (t * 8 + fx % 8) as u8,
                            eye: s.floor + 38 + t % 7,
                        };
                        let f = sim::render(&rom, &map, pose);
                        let n = (0..COLS * ROWS)
                            .filter(|i| geom::VIEW.contains(&(i % COLS)) && !f.drawn[*i])
                            .count();
                        views += 1;
                        if n > 0 {
                            bad += 1;
                            if bad < 9 {
                                println!(
                                    "{n} undrawn at {:.2} {:.2} {}",
                                    pose.x as f64 / 256.0,
                                    pose.y as f64 / 256.0,
                                    pose.theta
                                );
                            }
                        }
                    }
                }
            }
            println!("{bad} of {views} views have undrawn tiles");
        }
        // Wall distances against ones found by walking along each ray in tiny steps
        "depth" => {
            let mut off = Vec::new();
            for pose in views(400) {
                let ends = sim::render(&rom, &map, pose).ends;
                for c in geom::VIEW.filter(|c| ends[*c] > 0) {
                    let dir = geom::col_dir(pose.theta, c);
                    let at = |z: f64| {
                        let (x, y) = (pose.x as f64 + dir.dx * z, pose.y as f64 + dir.dy * z);
                        map.sector_at(x.floor() as i32, y.floor() as i32)
                    };
                    let z = (1..).find(|z| map.sector(at(*z as f64 / 4.0)).solid).unwrap();
                    let want = geom::s_of_z(z as f64 / 1024.0);
                    // Closer than the game lets anyone get, the tables stop.
                    if want < 180.0 {
                        off.push(((ends[c] as f64 - want).abs(), pose, c, ends[c], want));
                    }
                }
            }
            off.sort_by(|a, b| b.0.total_cmp(&a.0));
            let share = |d: f64| off.iter().filter(|o| o.0 > d).count() as f64 / off.len() as f64;
            for (_, p, c, got, want) in &off[..8] {
                let (x, y) = (p.x as f64 / 256.0, p.y as f64 / 256.0);
                println!("{x:.2} {y:.2} {} column {c}: scale {got}, not {want:.1}", p.theta);
            }
            println!(
                "{} columns. Off by more than 2 steps (4%): {:.2}%, more than 8 (19%): {:.2}%",
                off.len(),
                100.0 * share(2.0),
                100.0 * share(8.0)
            );
        }
        // Poses and the picture each should give, for tests/parity.py
        "expect" => {
            // Some from all over, some from inside the cut cells
            let all = views(20_000);
            let cut = |p: &&Pose| map.at(p.x >> 8, p.y >> 8) >= map::CUT;
            let poses = all[..120].iter().chain(all[120..].iter().filter(cut).take(60));
            let mut text = String::new();
            for q in poses {
                let f = sim::render(&rom, &map, *q);
                let hex = |d: &[u8]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
                text += &format!(
                    "{} {} {} {} {} {}\n",
                    q.x,
                    q.y,
                    q.theta,
                    q.eye,
                    hex(&f.nt),
                    hex(&f.ex)
                );
            }
            std::fs::write(out, text).unwrap();
        }
        "cart" => emit::write_all(&rom, &map, std::path::Path::new(out)),
        other => eprintln!("unknown command {other}"),
    }
}

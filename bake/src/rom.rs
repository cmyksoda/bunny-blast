//! Lays out every table and tile the way the cartridge holds them.

use crate::{geom::*, paint, vq};
use rayon::prelude::*;
use std::fmt::Write;

pub const BANK: usize = 8192;

// PRG banks (8 KB)
pub const B_THETA: usize = 0; // 8 banks, one page per view angle
pub const B_KAPPA: usize = 8; // boundary rows and slopes
pub const B_LOGS: usize = 9;
pub const B_STRIP: usize = 10; // 4 banks: wall texture steps down a column, plus wall tables
pub const B_EDGE: usize = 14; // 3 banks, 6 pair/fog sets of 5 pages in each
pub const B_CEIL: usize = 32; // 15 banks, and 15 more at PATTERN_STEP for the second pattern
pub const B_FLOOR: usize = 47; // the same
pub const PATTERN_STEP: usize = 64;
pub const B_UV: usize = 80; // 2 banks: floor pattern position by row; v forward, v backward
pub const B_CODE: usize = 82;

// Offsets in a theta page
pub const T_OCT: usize = 0; // ray octant | $80 when the floor's v runs backward
pub const T_M: usize = 32;
pub const T_LX: usize = 64;
pub const T_LY: usize = 96;
pub const T_KX: usize = 128;
pub const T_KY: usize = 160;
pub const T_LU: usize = 192; // log |direction| along the floor pattern's axes
pub const T_LV: usize = 224;

pub const P_LX: usize = 0; // B_LOGS: 13 pages, scale by gridline number and offset

// Offsets in every B_STRIP bank, in the gaps between the strips
pub const W_PAGE: usize = 0x600; // by wall index: first tile page, or row of the stripe table
pub const W_BANK: usize = 0x6C0;
pub const W_CHR: usize = 0xE00;
pub const W_LO: usize = 0xF00; // by scale: strip address, low and high
pub const W_HI: usize = 0x1700;
pub const W_RATIO: usize = 0x1600; // by lx or ly
pub const W_STRIPE: usize = 0x1E00; // by wall index | u phase, 8 phases

// CHR banks (4 KB) inside each half's 256 KB window. Flats: angle/side combination, plus 16
// for the second pattern. Tile 0 of bank 0 is blank haze.
pub const C_FLAT: usize = 0;
pub const C_MISC: usize = 15;
pub const C_STRIPE: usize = 31;
pub const C_EDGE: usize = 32; // 8
pub const C_WALL: usize = 40; // 24

/// 4 KB banks of the whole CHR for the sprites and the title
pub const C_SPRITES: usize = 128;
pub const C_TITLE: usize = 192;

/// First row of the view as a page of the compose buffer; rows are kept in this form.
pub const ROW0: usize = 0x60;

pub const LD_BIAS: i32 = 17;
/// Steps per octave and offsets of the floor pattern's own log scale.
pub const UV_OCT: f64 = 25.0;
pub const UV_BIAS: f64 = 19.0;
pub const UV_DIR: f64 = 14.0;
/// Rows this close to the horizon are too far away for a pattern.
pub const PLAIN_ROWS: usize = 4;
pub const WALL_PATS: usize = 4;
pub const EDGE_FOGS: usize = 4;
/// Beyond this scale everything is haze.
pub const S_FAR: usize = 28;

pub const KAPPA: [f64; 16] =
    [0.0, 0.05, 0.1, 0.17, 0.25, 0.35, 0.48, 0.65, 0.85, 1.1, 1.45, 1.9, 2.6, 3.6, 5.5, 9.0];

pub struct Rom {
    pub prg: Vec<u8>,
    /// Top-half window, then bottom-half window, 64 banks of 256 tiles each.
    pub chr: Vec<u8>,
    // Tables that live in the fixed bank
    pub exp_floor: Vec<u8>,  // 512: screen y below the horizon
    pub exp_ceil: Vec<u8>,   // 512: screen y above the horizon
    pub log_rel: Vec<u8>,    // 512: log2 height of (index-256), 0 when not positive
    pub fog_level: Vec<u8>,  // 256 by S
    pub flat_log: Vec<u8>,   // 256 by log height: same on the floor pattern's scale
    pub floor_page: Vec<u8>, // 256 by log height: height class as a page of $A000
    pub ceil_page: Vec<u8>,
    pub plain: Vec<u8>, // PLAIN_ROWS pages: tile for each row by the horizon, by log height
    /// First tiles of the misc bank, by fog level; the art follows them.
    pub misc: Vec<paint::Tile>,
    pub report: String,
}

/// PRG bank of the walls' `n`th bank: 17 to 31, then 62 to 79.
fn wall_prg(n: usize) -> usize {
    if n < 15 {
        17 + n
    } else {
        47 + n
    }
}

fn argmin(n: usize, f: impl Fn(usize) -> f64) -> usize {
    (0..n).min_by(|&a, &b| f(a).total_cmp(&f(b))).unwrap()
}

/// 32-way slope class: sign in bit 4.
pub fn kappa_class(k: f64) -> usize {
    let i = argmin(16, |i| (KAPPA[i] - k.abs()).abs() / (KAPPA[i] + 0.1));
    if k < 0.0 {
        i + 16
    } else {
        i
    }
}

fn kappa_value(class: usize) -> f64 {
    KAPPA[class & 15] * if class >= 16 { -1.0 } else { 1.0 }
}

pub fn row_step(row: usize) -> usize {
    (UV_OCT * (76.0 / (row as f64 * 8.0 + 4.0)).log2()).round() as usize
}

pub fn put_tile(chr: &mut [u8], bank: usize, n: usize, tile: &[u8]) {
    let at = bank * 4096 + n * 16;
    for y in 0..8 {
        for x in 0..8 {
            let c = tile[y * 8 + x];
            chr[at + y] |= (c & 1) << (7 - x);
            chr[at + y + 8] |= (c >> 1) << (7 - x);
        }
    }
}

pub fn build() -> Rom {
    let mut prg = vec![0u8; 128 * BANK];
    let mut chr = vec![0u8; 256 * 4096];
    let mut report = String::new();

    // Per-angle column data
    for theta in 0..256usize {
        let page = (B_THETA + theta / 32) * BANK + (theta % 32) * 256;
        let quarter = ((theta + 32) >> 6) & 3;
        for c in 0..COLS {
            let d = col_dir(theta as u8, c);
            let oct = (d.dx < 0.0) as u8 | ((d.dy < 0.0) as u8) << 1 | (!d.x_major as u8) << 2;
            let ld = |l: i32| (l - LD_BIAS).max(-255) as i8 as u8;
            // Floor pattern axes: turn the world back by whole quarters.
            let (du, dv) = match quarter {
                0 => (d.dx, d.dy),
                1 => (d.dy, -d.dx),
                2 => (-d.dx, -d.dy),
                _ => (-d.dy, d.dx),
            };
            let lw = |v: f64| {
                (UV_OCT * v.abs().max(1.0 / 512.0).log2() - UV_DIR).round().clamp(-255.0, -1.0)
                    as i32 as u8
            };
            let p = &mut prg[page..page + 256];
            p[T_OCT + c] = oct | ((dv < 0.0) as u8) << 7;
            p[T_M + c] = d.m as u8;
            p[T_LX + c] = if d.ldx - LD_BIAS < -255 { 1 } else { ld(d.ldx) };
            p[T_LY + c] = if d.ldy - LD_BIAS < -255 { 1 } else { ld(d.ldy) };
            p[T_KX + c] = 0x80 + kappa_class(d.kx) as u8;
            p[T_KY + c] = 0x80 + kappa_class(d.ky) as u8;
            p[T_LU + c] = lw(du);
            p[T_LV + c] = lw(dv);
        }
    }

    // Boundary geometry by screen y / 2: first row touched, row after the last, slope step
    let delta_of = |k: f64, y: f64| 8.0 * k * (y - HORIZON as f64) / FX;
    for class in 0..32 {
        let page = B_KAPPA * BANK + class * 256;
        for i in 0..80 {
            let y = i as f64 * 2.0;
            let delta = delta_of(kappa_value(class), y + 0.5);
            let di = argmin(10, |i| (paint::EDGE_DELTAS[i] - delta.abs()).abs());
            let h = paint::EDGE_DELTAS[di] / 2.0;
            let lo = ((y - h - 1.0) / 8.0).floor().max(0.0);
            let hi = ((y + 1.0 + h - 0.01) / 8.0).floor().clamp(lo, 19.0);
            let d = if delta < 0.0 { 9 - di } else { 9 + di };
            prg[page + i] = ROW0 as u8 + lo as u8;
            prg[page + 80 + i] = ROW0 as u8 + hi as u8 + 1;
            prg[page + 160 + i] = ((d % 4) * 64 + d / 4) as u8;
        }
    }

    // Scale by gridline distance
    for n in 0..13 {
        for f in 0..256 {
            let dist = (n * 256 + 256 - f) as f64 / 256.0;
            prg[B_LOGS * BANK + (P_LX + n) * 256 + f] =
                (s_of_z(dist).round().min(230.0) as i32 + LD_BIAS) as u8;
        }
    }

    // Wall texture steps: v offset << 3 | slope, by slope class / 2, scale / 4, row
    for k in 0..16 {
        let kv = (kappa_value((k & 7) * 2 + (k & 8) * 2)
            + kappa_value((k & 7) * 2 + 1 + (k & 8) * 2))
            / 2.0;
        for s in 0..48 {
            let p = px_per_unit(s as f64 * 4.0 + 1.5);
            let at = (B_STRIP + k / 4) * BANK + (k % 4) * 2048 + s * 32;
            for row in 0..ROWS {
                let yc = row as f64 * 8.0 + 4.0 - HORIZON as f64;
                let v = (-yc / p).round().rem_euclid(32.0) as u8;
                let sl = argmin(8, |i| (paint::SLOPES[i] - delta_of(kv, yc + HORIZON as f64)).abs())
                    as u8;
                prg[at + row] = v << 3 | sl;
            }
        }
    }

    let mut misc = Vec::new();
    for level in 0..EDGE_FOGS {
        let t = paint::plain_wall(level as f64 / EDGE_FOGS as f64);
        misc.push(t);
    }

    // Boundary tiles: pair (above, below) and fog -> 4 pages, two pair/fogs per CHR bank
    let sets: Vec<_> = (0..8)
        .into_par_iter()
        .map(|g| {
            let mut items = Vec::new();
            for pf in [g * 2, g * 2 + 1] {
                let (above, below, fog) =
                    (pf >> 3 & 1, pf >> 2 & 1, (pf & 3) as f64 / EDGE_FOGS as f64);
                for d in 0..19i32 {
                    for y in 0..48i32 {
                        items.push(vq::joined(&[
                            paint::edge(true, above, below, fog, d - 9, y - 20),
                            paint::edge(false, above, below, fog, d - 9, y - 20),
                        ]));
                    }
                }
            }
            vq::codebook(&items, 256)
        })
        .collect();
    for (g, set) in sets.iter().enumerate() {
        let _ =
            writeln!(report, "edges {g}: {} tiles, error {:.3}", set.tiles.len(), set.mean_error);
        for (n, t) in set.tiles.iter().enumerate() {
            put_tile(&mut chr, C_EDGE + g, n, &t[..64]);
            put_tile(&mut chr, 64 + C_EDGE + g, n, &t[64..]);
        }
        for (i, &t) in set.index.iter().enumerate() {
            let (pf, d, y) = (g * 2 + i / 912, i % 912 / 48, i % 48);
            let at =
                (B_EDGE + pf / 6) * BANK + (pf % 6) * 1280 + d / 4 * 256 + (d % 4) * 64 + y + 8;
            prg[at] = t;
        }
    }

    // Floors and ceilings: angle, side, height class -> 8 pages, one a row (the last two spare).
    // Each pattern of an angle and side shares one CHR bank between its height classes.
    for ceil in [false, true] {
        let combos = paint::TH_CLASSES * paint::TC_CLASSES;
        let sets: Vec<_> = (0..combos * 2)
            .into_par_iter()
            .map(|g| {
                let (th, tc, pat) = (g / 2 / paint::TC_CLASSES, g / 2 % paint::TC_CLASSES, g % 2);
                let mut items = Vec::new();
                for hc in 0..4 {
                    for row in PLAIN_ROWS..10 {
                        for i in 0..256 {
                            items.push(
                                paint::flat(ceil, pat, th, tc, row, hc, i >> 4, i & 15).to_vec(),
                            );
                        }
                    }
                }
                let plain: Vec<_> = (0..=paint::PLAIN_LEVELS)
                    .rev()
                    .map(|l| paint::plain(ceil, l).to_vec())
                    .collect();
                vq::codebook_after(&plain, &items, 256)
            })
            .collect();
        let (bank, half) = if ceil { (B_CEIL, 0) } else { (B_FLOOR, 64) };
        for (g, set) in sets.iter().enumerate() {
            let _ = writeln!(
                report,
                "{} {g}: {} tiles, error {:.3}",
                if ceil { "ceil" } else { "floor" },
                set.tiles.len(),
                set.mean_error
            );
            for (n, t) in set.tiles.iter().enumerate() {
                put_tile(&mut chr, half + C_FLAT + g / 2 + g % 2 * 16, n, t);
            }
            for (hc, rows) in set.index.chunks(set.index.len() / 4).enumerate() {
                prg[(bank + g / 2 + g % 2 * PATTERN_STEP) * BANK + hc * 2048..][..rows.len()]
                    .copy_from_slice(rows);
            }
        }
    }

    // Walls
    let mut wall_page = vec![0u8; 192];
    let mut wall_bank = vec![0u8; 192];
    let mut wall_chr = vec![0u8; 192];
    let mut stripe = vec![0u8; 256 * 2];
    let mut next_page = 0usize;
    let stripes: Vec<Vec<u8>> = (0..3 * 11 * 8)
        .map(|i| {
            let (rc, sc, u) = (i / 88, i / 8 % 11 + 1, i % 8);
            paint::wall(0, sc, rc, u as f64 * 2.0 + 1.0, 0.0, 4).to_vec()
        })
        .collect();
    let set = vq::codebook(&stripes, 256);
    let _ = writeln!(report, "stripes: {} tiles, error {:.3}", set.tiles.len(), set.mean_error);
    for (n, t) in set.tiles.iter().enumerate() {
        put_tile(&mut chr, C_STRIPE, n, t);
        put_tile(&mut chr, 64 + C_STRIPE, n, t);
    }
    for (i, &t) in set.index.iter().enumerate() {
        let (rc, sc, u) = (i / 88, i / 8 % 11 + 1, i % 8);
        let w = rc * 16 + sc;
        stripe[w * 8 + u] = t;
        wall_chr[w] = C_STRIPE as u8;
    }
    const GROUPS: [&[usize]; 8] = [&[1, 2, 3], &[4], &[5], &[6], &[7], &[8], &[9], &[10, 11]];
    for pat in 1..WALL_PATS {
        let sets: Vec<_> = GROUPS
            .par_iter()
            .map(|scs| {
                let mut items = Vec::new();
                for &sc in *scs {
                    let pages = u_pages(sc);
                    for rc in 0..3 {
                        for u in 0..pages {
                            for i in 0..256usize {
                                let uc = (u as f64 + 0.5) * 16.0 / pages as f64;
                                items.push(
                                    paint::wall(pat, sc, rc, uc, (i >> 3) as f64 + 0.5, i & 7)
                                        .to_vec(),
                                );
                            }
                        }
                    }
                }
                vq::codebook(&items, 256)
            })
            .collect();
        for (g, (set, scs)) in sets.iter().zip(GROUPS).enumerate() {
            let _ = writeln!(
                report,
                "wall {pat}.{g}: {} tiles, error {:.3}",
                set.tiles.len(),
                set.mean_error
            );
            let cbank = C_WALL + (pat - 1) * 8 + g;
            for (n, t) in set.tiles.iter().enumerate() {
                put_tile(&mut chr, cbank, n, t);
                put_tile(&mut chr, 64 + cbank, n, t);
            }
            let mut from = 0;
            for &sc in scs {
                let pages = u_pages(sc);
                for rc in 0..3 {
                    // A combination's pages stay inside one 8 KB bank.
                    if next_page % 32 + pages > 32 {
                        next_page = next_page.next_multiple_of(32);
                    }
                    let w = pat * 48 + rc * 16 + sc;
                    wall_bank[w] = 0x80 | wall_prg(next_page / 32) as u8;
                    wall_chr[w] = cbank as u8;
                    wall_page[w] = 0xA0 + (next_page % 32) as u8;
                    let at = wall_prg(next_page / 32) * BANK + next_page % 32 * 256;
                    prg[at..at + pages * 256].copy_from_slice(&set.index[from..from + pages * 256]);
                    from += pages * 256;
                    next_page += pages;
                }
            }
        }
    }
    let _ = writeln!(report, "wall banks used: {}", next_page.div_ceil(32));

    assert!(
        wall_prg(next_page.div_ceil(32) - 1) < B_UV,
        "walls need {} banks",
        next_page.div_ceil(32)
    );
    for bank in B_STRIP..B_STRIP + 4 {
        let b = &mut prg[bank * BANK..][..BANK];
        b[W_PAGE..][..192].copy_from_slice(&wall_page);
        b[W_BANK..][..192].copy_from_slice(&wall_bank);
        b[W_CHR..][..192].copy_from_slice(&wall_chr);
        b[W_STRIPE..][..512].copy_from_slice(&stripe);
        for l in 0..256 {
            // Stored values are log2 minus a bias, so always negative.
            let log = (l as f64 - 256.0 + LD_BIAS as f64) / 32.0;
            let strip = l.min(191) / 4 * 32;
            b[W_LO + l] = strip as u8;
            b[W_HI + l] = (strip >> 8) as u8;
            b[W_RATIO + l] = argmin(3, |i| (paint::RATIOS[i].log2() + log).abs()) as u8 * 16;
        }
    }

    // Floor pattern position by row: camera phase, then distance along the ray
    for ph in 0..16 {
        for i in 0..256 {
            let cells = 2f64.powf((i as f64 - UV_BIAS) / UV_OCT) / 76.0 * FY / 64.0;
            let at = |sign: f64| {
                ((sign * cells * 512.0).round() as i64 + ph as i64 * 16 + 8).rem_euclid(256) as u8
                    >> 4
            };
            for back in 0..2 {
                let b = (B_UV + back) * BANK;
                prg[b + ph * 256 + i] = at(1.0) << 4;
                prg[b + 0x1000 + ph * 256 + i] = at(if back == 1 { -1.0 } else { 1.0 });
            }
        }
    }

    let height = |lh: usize| 2f64.powf(lh as f64 / 32.0);
    let hc = |classes: [f64; 4]| {
        (0..256)
            .map(|lh| 0xA0 + argmin(4, |k| (classes[k] / height(lh)).ln().abs()) as u8 * 8)
            .collect::<Vec<u8>>()
    };
    let plain = (0..PLAIN_ROWS * 256)
        .map(|i| {
            let z = height(i % 256) * FY / 64.0 / ((i / 256) as f64 * 8.0 + 4.0);
            (paint::PLAIN_LEVELS as f64 * (1.0 - paint::fog_at(z))).round() as u8
        })
        .collect();
    Rom {
        exp_floor: (0..512).map(|t| (HORIZON + exp_y(t)).min(160) as u8).collect(),
        exp_ceil: (0..512).map(|t| (HORIZON - exp_y(t)).max(0) as u8).collect(),
        log_rel: (0..512)
            .map(|i| if i <= 256 { 0 } else { log_h(i - 256).clamp(1, 255) as u8 })
            .collect(),
        fog_level: (0..256)
            .map(|s| {
                let z = FY / (64.0 * px_per_unit(s as f64));
                (paint::fog_at(z) * EDGE_FOGS as f64).round() as u8
            })
            .collect(),
        flat_log: (0..256)
            .map(|lh| (lh as f64 * UV_OCT / 32.0 + UV_BIAS + UV_DIR).round() as u8)
            .collect(),
        floor_page: hc(paint::FLOOR_HC),
        ceil_page: hc(paint::CEIL_HC),
        plain,
        prg,
        chr,
        misc,
        report,
    }
}

/// Close walls need finer texture positions than far ones.
pub fn u_pages(sc: usize) -> usize {
    match sc {
        1..=3 => 4,
        4..=6 => 8,
        _ => 16,
    }
}

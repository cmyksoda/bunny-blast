//! Paints ideal 8x8 tiles in the four color roles: 0 haze, 1 white, 2 mid, 3 dark.

use crate::geom::*;

pub type Tile = [u8; 64];
type Mix = [f64; 4];

/// Slope of wall detail across one tile, in pixels.
pub const SLOPES: [f64; 8] = [-15.0, -9.0, -5.0, -1.7, 1.7, 5.0, 9.0, 15.0];
/// Rise of a boundary across one tile, in pixels.
pub const EDGE_DELTAS: [f64; 10] = [0.0, 1.0, 2.0, 3.0, 4.5, 6.5, 9.0, 12.5, 18.0, 28.0];
/// Wall foreshortening classes.
pub const RATIOS: [f64; 3] = [0.88, 1.45, 3.2];
pub const TH_CLASSES: usize = 5;
pub const TC_CLASSES: usize = 3;
pub const FLOOR_HC: [f64; 4] = [16.0, 29.0, 42.0, 66.0];
pub const CEIL_HC: [f64; 4] = [30.0, 52.0, 74.0, 105.0];
pub const PLAIN_LEVELS: usize = 16;

pub const LOOK_WALL: usize = 1;

const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// How much haze covers something `z` cells away.
pub fn fog_at(z: f64) -> f64 {
    ((z - 2.2) / 5.0).clamp(0.0, 1.0)
}

fn solid(i: usize) -> Mix {
    let mut m = [0.0; 4];
    m[i] = 1.0;
    m
}
fn half(a: usize, b: usize) -> Mix {
    let mut m = [0.0; 4];
    m[a] += 0.5;
    m[b] += 0.5;
    m
}

fn heart(x: f64, y: f64, r: f64) -> bool {
    let (x, y) = (x.abs() / r, y / r);
    let lobes = (x - 0.5).powi(2) + (y - 0.25).powi(2) < 0.29;
    let tip = y < 0.35 && y > -1.0 && x < (y + 1.0) * 0.78;
    lobes || tip
}

fn wrap(v: f64, p: f64) -> f64 {
    v.rem_euclid(p)
}
fn centered(v: f64, p: f64) -> f64 {
    wrap(v + p / 2.0, p) - p / 2.0
}

/// Wall patterns; u, v in height units, v up. All repeat every 32 units, and all but the
/// stripes also repeat when shifted by (16, 16), which halves their tables.
pub fn wall_pat(pat: usize, u: f64, v: f64) -> Mix {
    match pat {
        0 => {
            if wrap(u, 16.0) < 8.0 {
                solid(1)
            } else {
                solid(2)
            }
        }
        1 => {
            let near = heart(centered(u - 8.0, 32.0), centered(v - 8.0, 32.0), 7.5)
                || heart(centered(u - 24.0, 32.0), centered(v - 24.0, 32.0), 7.5);
            if near {
                solid(1)
            } else {
                solid(2)
            }
        }
        2 => {
            let row = (wrap(v, 32.0) / 16.0).floor();
            let bu = wrap(u + row * 16.0, 32.0);
            let bv = wrap(v, 16.0);
            if bu < 1.6 || bv < 1.6 {
                solid(3)
            } else if bv > 12.5 && bv < 14.2 && bu > 4.0 && bu < 24.0 {
                solid(1)
            } else {
                solid(2)
            }
        }
        _ => {
            // Quilt: diamonds with a button where the seams meet.
            let (a, b) = (centered(u + v, 32.0), centered(u - v, 32.0));
            let button =
                |cu: f64, cv: f64| centered(u - cu, 32.0).hypot(centered(v - cv, 32.0)) < 3.4;
            if button(0.0, 0.0) || button(16.0, 16.0) {
                solid(3)
            } else if a.abs() < 1.5 || b.abs() < 1.5 {
                solid(1)
            } else {
                solid(2)
            }
        }
    }
}

/// Floor and ceiling patterns; symmetric under quarter turns.
fn flat_pat(ceil: bool, pat: usize, u: f64, v: f64) -> Mix {
    let (a, b) = (wrap(u, 32.0) < 16.0, wrap(v, 32.0) < 16.0);
    match (ceil, pat) {
        (false, 0) => {
            if a ^ b {
                solid(2)
            } else {
                solid(1)
            }
        }
        (false, _) => match (a, b) {
            (true, true) => solid(2),
            (false, false) => solid(1),
            _ => half(1, 2),
        },
        (true, 0) => {
            let star = |x: f64, y: f64| x.abs().powf(0.62) + y.abs().powf(0.62) < 7f64.powf(0.62);
            let hit = star(centered(u - 8.0, 32.0), centered(v - 8.0, 32.0))
                || star(centered(u - 24.0, 32.0), centered(v - 24.0, 32.0));
            if hit {
                solid(1)
            } else {
                solid(2)
            }
        }
        (true, _) => {
            let seam = centered(u + v, 32.0).abs().min(centered(u - v, 32.0).abs());
            if seam < 3.0 {
                solid(1)
            } else {
                solid(2)
            }
        }
    }
}

/// Resolves a supersampled mix plus fog into one color role.
fn pick(mix: Mix, fog: f64, x: usize, y: usize) -> u8 {
    let th = (BAYER[y & 3][x & 3] as f64 + 0.5) / 16.0;
    if th < fog {
        return 0;
    }
    // Sharpening keeps shapes crisp and leaves dither for true halftones.
    let w = mix.map(|m| m * m * m);
    let total: f64 = w.iter().sum();
    let th2 = (BAYER[(y + 1) & 3][(x + 2) & 3] as f64 + 0.5) / 16.0 * total;
    let mut acc = 0.0;
    for i in [3, 2, 0, 1] {
        acc += w[i];
        if th2 < acc {
            return i as u8;
        }
    }
    1
}

fn paint(fog: impl Fn(f64) -> f64, sample: impl Fn(f64, f64) -> Mix) -> Tile {
    const N: usize = 4;
    let mut out = [0u8; 64];
    for y in 0..8 {
        for x in 0..8 {
            let mut mix = [0.0; 4];
            for j in 0..N {
                for i in 0..N {
                    let sx = x as f64 + (i as f64 + 0.5) / N as f64 - 4.0;
                    let sy = y as f64 + (j as f64 + 0.5) / N as f64 - 4.0;
                    let m = sample(sx, sy);
                    for k in 0..4 {
                        mix[k] += m[k] / (N * N) as f64;
                    }
                }
            }
            out[y * 8 + x] = pick(mix, fog(y as f64 - 3.5), x, y);
        }
    }
    out
}

pub fn sc_center(sc: usize) -> f64 {
    sc as f64 * 16.0 + 8.0
}

/// u, v: height units at the tile's center. slope: index into SLOPES.
pub fn wall(pat: usize, sc: usize, rc: usize, u: f64, v: f64, slope: usize) -> Tile {
    let p = px_per_unit(sc_center(sc));
    let z = FY / (64.0 * p);
    let (du, dv) = (RATIOS[rc] * z / FX * 64.0, 1.0 / p);
    let slope = SLOPES[slope] / 8.0;
    let fog = fog_at(z);
    paint(|_| fog, |x, y| wall_pat(pat, u + x * du, v - (y - slope * x) * dv))
}

/// th: view angle folded into a quarter turn; tc: left, middle or right of the screen;
/// row: tiles from the horizon; u, v: phases 0..16 of the 32-unit pattern.
pub fn flat(
    ceil: bool,
    pat: usize,
    th: usize,
    tc: usize,
    row: usize,
    hc: usize,
    u: usize,
    v: usize,
) -> Tile {
    let phi = ((th as f64 + 0.5) * 90.0 / TH_CLASSES as f64 - 45.0).to_radians();
    let (s, c) = phi.sin_cos();
    let t0 = (tc as f64 - 1.0) * 0.66;
    let h = if ceil { CEIL_HC[hc] } else { FLOOR_HC[hc] };
    let yc = row as f64 * 8.0 + 4.0;
    let at = |z: f64, t: f64| ((c - t * s) * z * 64.0, (s + t * c) * z * 64.0);
    let zf = |y: f64| h * FY / 64.0 / (yc + if ceil { -y } else { y }).max(0.5);
    let (u0, v0) = at(zf(0.0), t0);
    let (uc, vc) = ((u as f64 + 0.5) * 2.0, (v as f64 + 0.5) * 2.0);
    paint(
        |y| fog_at(zf(y)),
        |x, y| {
            let (uu, vv) = at(zf(y), t0 + x / FX);
            flat_pat(ceil, pat, uc + uu - u0, vc + vv - v0)
        },
    )
}

/// A floor or ceiling too far away for its pattern, `level` of PLAIN_LEVELS hazy.
pub fn plain(ceil: bool, level: usize) -> Tile {
    let mix = if ceil { solid(2) } else { half(1, 2) };
    paint(|_| level as f64 / PLAIN_LEVELS as f64, |_, _| mix)
}

/// A wall too far away for its pattern.
pub fn plain_wall(fog: f64) -> Tile {
    paint(|_| fog, |_, _| solid(2))
}

/// Boundary tile. d: signed index into EDGE_DELTAS; y: boundary at the tile's center,
/// from its top. The palette is the upper surface's when y >= 4.
pub fn edge(top_half: bool, above: usize, below: usize, fog: f64, d: i32, y: i32) -> Tile {
    let delta = EDGE_DELTAS[d.unsigned_abs() as usize] * d.signum() as f64;
    // A side drawn in the other side's palette only has haze, white and an outline.
    let look = |kind: usize, own: bool| match (kind, top_half, own) {
        (LOOK_WALL, _, true) => solid(2),
        (LOOK_WALL, _, false) => half(0, 1),
        (_, true, true) => solid(2),
        (_, true, false) => solid(0),
        (_, false, true) => half(1, 2),
        (_, false, false) => half(0, 1),
    };
    let (a, b) = (look(above, y >= 4), look(below, y < 4));
    let line_above = above == LOOK_WALL || below != LOOK_WALL;
    let yb = y as f64 - 4.0;
    let run = (1.0 + (delta / 8.0).powi(2)).sqrt();
    paint(
        |_| fog,
        |sx, sy| {
            let dist = (sy - (yb + delta / 8.0 * sx)) / run;
            let line =
                if line_above { dist < 0.0 && dist > -1.3 } else { dist >= 0.0 && dist < 1.3 };
            if line {
                solid(3)
            } else if dist < 0.0 {
                a
            } else {
                b
            }
        },
    )
}

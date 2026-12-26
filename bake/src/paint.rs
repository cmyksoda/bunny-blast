//! Paints ideal 8x8 tiles in the four color roles: 0 haze, 1 white, 2 mid, 3 dark.

use crate::geom::*;

pub type Tile = [u8; 64];
type Mix = [f64; 4];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Key {
    Haze,
    /// scale class, ratio class, u phase, v phase, slope class
    Wall { pat: u8, sc: u8, rc: u8, u: u8, v: u8, sl: u8 },
    /// folded angle class, side class, row from the horizon, height class
    Flat { ceil: bool, pat: u8, th: u8, tc: u8, row: u8, hc: u8, u: u8, v: u8 },
    /// Boundary between two surfaces. `own_*`: the tile's palette is that side's own.
    /// d: signed index into EDGE_DELTAS; y: boundary at the tile's center, from its top.
    Edge { above: u8, below: u8, own_above: bool, own_below: bool, fog: u8, d: i8, y: i8 },
}

pub const WALL_U: usize = 16;
pub const WALL_V: usize = 32;
pub const SLOPES: [f64; 8] = [-15.0, -9.0, -5.0, -1.7, 1.7, 5.0, 9.0, 15.0];
pub const EDGE_DELTAS: [f64; 10] = [0.0, 1.0, 2.0, 3.0, 4.5, 6.5, 9.0, 12.5, 18.0, 28.0];
pub const FOG_LEVELS: u8 = 5;

pub const EDGE_FLOOR: u8 = 0;
pub const EDGE_WALL: u8 = 1;
pub const EDGE_CEIL: u8 = 2;

const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

pub fn fog_at(z: f64) -> f64 {
    ((z - 2.6) / 6.4).clamp(0.0, 1.0)
}

fn solid(i: usize) -> Mix { let mut m = [0.0; 4]; m[i] = 1.0; m }
fn half(a: usize, b: usize) -> Mix { let mut m = [0.0; 4]; m[a] += 0.5; m[b] += 0.5; m }

fn heart(x: f64, y: f64, r: f64) -> bool {
    let (x, y) = (x.abs() / r, y / r);
    let lobes = (x - 0.5).powi(2) + (y - 0.25).powi(2) < 0.29;
    let tip = y < 0.35 && y > -1.0 && x < (y + 1.0) * 0.78;
    lobes || tip
}

fn wrap(v: f64, p: f64) -> f64 { v.rem_euclid(p) }
fn centered(v: f64, p: f64) -> f64 { wrap(v + p / 2.0, p) - p / 2.0 }

/// Wall patterns; u, v in height units, v up.
fn wall_pat(pat: u8, u: f64, v: f64) -> Mix {
    match pat {
        0 => if wrap(u, 16.0) < 8.0 { solid(1) } else { solid(2) },
        1 => {
            let near = heart(centered(u - 8.0, 32.0), centered(v - 8.0, 32.0), 7.5)
                || heart(centered(u - 24.0, 32.0), centered(v - 24.0, 32.0), 7.5);
            if near { solid(1) } else { solid(2) }
        }
        2 => {
            let row = (wrap(v, 32.0) / 16.0).floor();
            let bu = wrap(u + row * 16.0, 32.0);
            let bv = wrap(v, 16.0);
            if bu < 1.6 || bv < 1.6 { solid(3) }
            else if bv > 12.5 && bv < 14.2 && bu > 4.0 && bu < 24.0 { solid(1) }
            else { solid(2) }
        }
        _ => {
            let (a, b) = (wrap(u, 32.0) < 16.0, wrap(v, 32.0) < 16.0);
            match (a, b) { (true, true) => solid(2), (false, false) => solid(1), _ => half(1, 2) }
        }
    }
}

/// Floor and ceiling patterns; symmetric under quarter turns.
fn flat_pat(ceil: bool, u: f64, v: f64) -> Mix {
    if ceil {
        let star = |x: f64, y: f64| { let (x, y) = (x.abs(), y.abs()); x.powf(0.62) + y.powf(0.62) < 7f64.powf(0.62) };
        let hit = star(centered(u - 8.0, 32.0), centered(v - 8.0, 32.0))
            || star(centered(u - 24.0, 32.0), centered(v - 24.0, 32.0));
        if hit { solid(1) } else { solid(2) }
    } else if (wrap(u, 32.0) < 16.0) ^ (wrap(v, 32.0) < 16.0) { solid(2) } else { solid(1) }
}

/// Resolves a supersampled mix plus fog into one color role.
fn pick(mix: Mix, fog: f64, x: usize, y: usize) -> u8 {
    let th = (BAYER[y & 3][x & 3] as f64 + 0.5) / 16.0;
    if th < fog { return 0; }
    // Sharpening keeps shapes crisp and leaves dither for true halftones.
    let w: Vec<f64> = mix.iter().map(|m| m * m * m).collect();
    let total: f64 = w.iter().sum();
    let th2 = (BAYER[(y + 1) & 3][(x + 2) & 3] as f64 + 0.5) / 16.0 * total;
    let mut acc = 0.0;
    for i in [3, 2, 0, 1] {
        acc += w[i];
        if th2 < acc { return i as u8; }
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
                    for k in 0..4 { mix[k] += m[k] / (N * N) as f64; }
                }
            }
            out[y * 8 + x] = pick(mix, fog(y as f64 - 3.5), x, y);
        }
    }
    out
}

pub fn sc_center(sc: u8) -> f64 { sc as f64 * 16.0 + 8.0 }
pub const RATIOS: [f64; 3] = [0.88, 1.45, 3.2];
pub const TH_CLASSES: usize = 6;
pub const HC_HEIGHTS: [f64; 4] = [12.0, 26.0, 42.0, 80.0];

pub fn paint_key(key: Key) -> Tile {
    match key {
        Key::Haze => [0; 64],
        Key::Wall { pat, sc, rc, u, v, sl } => {
            let p = px_per_unit(sc_center(sc));
            let z = FY / (64.0 * p);
            let du = RATIOS[rc as usize] * z / FX * 64.0;
            let dv = 1.0 / p;
            let (uc, vc) = ((u as f64 + 0.5) * 32.0 / WALL_U as f64, (v as f64 + 0.5) * 32.0 / WALL_V as f64);
            let slope = SLOPES[sl as usize] / 8.0;
            let fog = fog_at(z);
            paint(|_| fog, |x, y| wall_pat(pat, uc + x * du, vc - (y - slope * x) * dv))
        }
        Key::Flat { ceil, pat: _, th, tc, row, hc, u, v } => {
            let phi = ((th as f64 + 0.5) * 90.0 / TH_CLASSES as f64 - 45.0).to_radians();
            let (s, c) = phi.sin_cos();
            let t0 = (tc as f64 - 1.0) * 0.66;
            let h = HC_HEIGHTS[hc as usize];
            let yc = row as f64 * 8.0 + 4.0;
            let zc = h * FY / 64.0 / yc;
            let at = |z: f64, t: f64| ((c - t * s) * z * 64.0, (s + t * c) * z * 64.0);
            let (u0, v0) = at(zc, t0);
            let (uc, vc) = ((u as f64 + 0.5) * 2.0, (v as f64 + 0.5) * 2.0);
            let sign = if ceil { -1.0 } else { 1.0 };
            let zf = |y: f64| h * FY / 64.0 / (yc + sign * y).max(0.5);
            paint(|y| fog_at(zf(y)), |x, y| {
                let (uu, vv) = at(zf(y), t0 + x / FX);
                flat_pat(ceil, uc + uu - u0, vc + vv - v0)
            })
        }
        Key::Edge { above, below, own_above, own_below, fog, d, y } => {
            let delta = EDGE_DELTAS[d.unsigned_abs() as usize] * (d.signum() as f64);
            let f = fog as f64 / FOG_LEVELS as f64;
            // A side drawn in the other side's palette only has haze, white and an outline.
            let flat = |kind: u8, own: bool| match (kind, own) {
                (EDGE_FLOOR, true) => half(1, 2),
                (EDGE_FLOOR, false) => half(0, 1),
                (_, true) => solid(2),
                (EDGE_CEIL, false) => solid(0),
                (_, false) => half(0, 1),
            };
            let (above_mix, below_mix) = (flat(above, own_above), flat(below, own_below));
            let line_above = above == EDGE_WALL || below != EDGE_WALL;
            let yb = y as f64 - 4.0;
            let run = (1.0 + (delta / 8.0).powi(2)).sqrt();
            paint(|_| f, |sx, sy| {
                let dist = (sy - (yb + delta / 8.0 * sx)) / run;
                let line = if line_above { dist < 0.0 && dist > -1.3 } else { dist >= 0.0 && dist < 1.3 };
                if line { solid(3) } else if dist < 0.0 { above_mix } else { below_mix }
            })
        }
    }
}

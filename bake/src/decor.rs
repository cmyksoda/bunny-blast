//! What the walls show: a bunny's poster or an ice cream in a window, over a paneled base.
//!
//! u runs along a cell and v up from the floor, both in height units. Left and right halves are alike,
//! and what only one design has sits over the horizon: the tables count on both.

use crate::paint::*;

pub const DESIGNS: usize = 2;
pub const BUNNY: usize = 0;
const OWN: [u8; DESIGNS] = [1, 0];
/// Palette of the poster's paper and the cone
const BUTTER: u8 = 3;

/// Palette of a wall's own colors
pub fn own(design: usize) -> u8 {
    OWN[design]
}

/// How far a point is outside of a box, negative inside
fn outside(u: f64, v: f64, left: f64, bottom: f64, top: f64) -> f64 {
    ((u - 32.0).abs() - (32.0 - left)).max(bottom - v).max(v - top)
}
fn disc(x: f64, y: f64, r: f64) -> f64 {
    x.hypot(y) - r
}
fn oval(x: f64, y: f64, a: f64, b: f64) -> f64 {
    ((x / a).hypot(y / b) - 1.0) * a.min(b)
}
/// A heart about 1 across each way, y up
fn heart(x: f64, y: f64) -> bool {
    let (x, y) = (x.abs(), y + 0.12);
    if y + x > 1.0 {
        (x - 0.25).hypot(y - 0.75) < 0.3536
    } else {
        x < y
    }
}

/// Mix of roles and the palette at a point of a wall `tall` units high
pub fn wall(design: usize, u: f64, v: f64, tall: f64) -> (Mix, u8) {
    let pal = OWN[design];
    let (white, mid, dark) = ((solid(1), pal), (solid(2), pal), (solid(3), pal));
    let u = u.rem_euclid(64.0);
    let x = (u - 32.0).abs();

    // Icing drips from the top, most where the picture hangs.
    let wave = (x * std::f64::consts::TAU / 16.0).cos().max(-0.35);
    let drip = tall - 7.5 - 4.0 * wave - if x < 8.0 { 1.5 } else { 0.0 };
    if v > drip || v < 5.0 {
        return white;
    }
    if v > drip - 1.7 || v < 6.6 {
        return dark;
    }
    // the rail
    if (36.5..40.0).contains(&v) {
        return white;
    }
    if (34.9..41.3).contains(&v) || x > 31.1 {
        return dark;
    }
    if v < 35.0 {
        let d = outside(u, v, 6.0, 10.0, 31.0);
        return match d {
            d if d >= 0.9 => mid,
            d if d > -0.9 => dark,
            d if d > -2.8 && v > 28.0 => white,
            _ if heart((u - 32.0) / 9.0, (v - 17.6) / 9.0) => dark,
            _ => (blend(2, 3, 0.22), pal),
        };
    }
    let dots = |p: f64| centered(p, 8.0).abs();
    let paper = if dots(u) + dots(v) < 1.7 { white } else { mid };
    if design == BUNNY {
        poster(u, x, v, paper, white, dark)
    } else {
        window(u, x, v, paper, white, dark)
    }
}

type Look = (Mix, u8);

/// The pictures are drawn a bit bigger than they fit between the horizon and the icing.
const SMALLER: f64 = 1.13;

fn poster(u: f64, x: f64, v: f64, paper: Look, white: Look, dark: Look) -> Look {
    let inner = |i| (solid(i), BUTTER);
    match outside(u, v, 11.0, 51.0, 86.5) {
        d if d > 1.2 => return paper,
        d if d > -0.6 => return dark,
        d if d > -2.8 => return white,
        d if d > -4.0 => return inner(3),
        _ => {}
    }
    let (u, x, v) = (32.0 + (u - 32.0) * SMALLER, x * SMALLER, 41.0 + (v - 51.0) * SMALLER);
    let ear = |a, b| oval(x - 6.0, v - 67.5, a, b);
    let bunny = oval(x, v - 53.5, 13.0, 8.6).min(ear(3.7, 8.6));
    if disc(x - 5.2, v - 54.5, 1.7) < 0.0 || heart((u - 32.0) / 4.5, (v - 49.4) / 4.0) {
        inner(3)
    } else if ear(1.5, 5.4) < 0.0 || oval(x - 8.6, v - 50.8, 2.0, 1.2) < 0.0 {
        inner(2)
    } else if bunny < -0.3 {
        inner(1)
    } else if bunny < 1.3 {
        inner(3)
    } else {
        inner(2)
    }
}

fn window(u: f64, x: f64, v: f64, paper: Look, white: Look, dark: Look) -> Look {
    match outside(u, v, 9.0, 52.0, 86.5) {
        d if d > 3.2 => return paper,
        d if d > 1.7 => return dark,
        d if d > -1.0 => return white,
        d if d > -2.4 => return dark,
        _ => {}
    }
    let (ice, cone) = (|i| (solid(i), dark.1), |i| (solid(i), BUTTER));
    let (x, v) = (x * SMALLER, 41.4 + (v - 52.0) * SMALLER);
    let drip = 1.6 * (x * 0.9).cos();
    let low = disc(x, v - 60.0, 9.6).min(oval(x, v - 55.2, 11.2, 2.8));
    let top = disc(x, v - 69.0, 7.6);
    if disc(x, v - 76.6, 2.3) < 0.0 {
        return ice(3);
    }
    if top < 1.0 && v > 62.6 + drip {
        return match top {
            t if t > -1.5 || v < 63.8 + drip => ice(3),
            _ if disc(x - 3.2, v - 71.8, 1.4) < 0.0 => ice(1),
            _ => ice(2),
        };
    }
    if low < 0.0 {
        let sprinkle = centered(x + v * 0.6, 7.0).abs() < 1.5 && centered(v - x * 0.35, 6.0).abs() < 0.8;
        return ice(if low > -1.5 { 3 } else if sprinkle { 2 } else { 1 });
    }
    let half = (v - 41.8) * 0.68;
    if v < 54.0 && x < half {
        let waffle = |way: f64| centered(x * 1.3 + v * way, 5.2).abs() < 0.55;
        let edge = half - x < 1.5 || v > 52.8;
        return cone(if edge || waffle(1.0) || waffle(-1.0) { 3 } else { 2 });
    }
    // The glass has the haze's color, which every palette knows, so colors never clash in it.
    (solid(0), 0)
}

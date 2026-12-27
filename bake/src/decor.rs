//! What the walls show: a bunny's portrait or an ice cream in a window, between level bands.
//!
//! u runs along a cell and v up from the floor, both in height units. Left and right halves are alike,
//! and what only one design has sits over the horizon: the tables count on both. Away from the pictures
//! a wall is the same all along, so the tables can spend their room on where the pictures are.

use crate::paint::*;

pub const DESIGNS: usize = 2;
pub const BUNNY: usize = 0;
const OWN: [u8; DESIGNS] = [1, 0];

/// Palette of a wall's own colors
pub fn own(design: usize) -> u8 {
    OWN[design]
}

/// Everything that isn't a level band is this close to a cell's middle.
pub const HALF: f64 = 19.0;

/// How far a point is outside of a box around the middle, negative inside
fn outside(x: f64, v: f64, half: f64, bottom: f64, top: f64) -> f64 {
    (x - half).max(bottom - v).max(v - top)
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

/// Mix of roles at a point of a wall `tall` units high
pub fn wall(design: usize, u: f64, v: f64, tall: f64) -> Mix {
    let (white, mid, dark) = (solid(1), solid(2), solid(3));
    let x = (u.rem_euclid(64.0) - 32.0).abs();

    // Icing along the top, with drips over the picture
    let drips = if x < HALF { 1.6 - 1.6 * (x * std::f64::consts::TAU / HALF * 1.5).cos() } else { 0.0 };
    let icing = tall - 7.0 + drips;
    if v > icing || v < 8.0 {
        return white;
    }
    if v > icing - 1.7 || v < 9.7 {
        return dark;
    }
    // the rail
    if (36.5..41.0).contains(&v) {
        return white;
    }
    if (34.9..42.6).contains(&v) {
        return dark;
    }
    if v < 35.0 {
        return match outside(x, v, HALF, 13.0, 31.5) {
            d if d > 0.0 => mid,
            d if d > -1.7 => dark,
            _ if heart(x / 11.0, (v - 17.0) / 11.0) => white,
            _ => blend(2, 3, 0.3),
        };
    }
    match outside(x, v, HALF, 48.5, 84.5) {
        d if d > 0.0 => mid,
        d if d > -1.7 => dark,
        d if d > -4.6 => white,
        d if d > -6.0 => dark,
        _ if design == BUNNY => bunny(x, v),
        _ => ice_cream(x, v),
    }
}

/// Between 54.5 and 78.5, and 13 to each side
fn bunny(x: f64, v: f64) -> Mix {
    let ear = |a, b| oval(x - 4.8, v - 70.5, a, b);
    let head = oval(x, v - 60.5, 11.0, 7.6).min(ear(3.4, 7.6));
    if disc(x - 4.6, v - 61.0, 1.6) < 0.0 || oval(x, v - 58.0, 1.5, 1.0) < 0.0 {
        solid(3)
    } else if ear(1.3, 5.0) < 0.0 || oval(x - 7.7, v - 57.8, 1.9, 1.2) < 0.0 {
        solid(0)
    } else if head < 0.0 {
        solid(1)
    } else if head < 1.5 {
        solid(3)
    } else {
        solid(0)
    }
}

fn ice_cream(x: f64, v: f64) -> Mix {
    let scoop = disc(x, v - 70.0, 7.4);
    let half = (v - 54.0) * 0.6;
    if v > 66.0 && scoop < 0.0 {
        return match scoop {
            d if d > -1.5 || v < 67.4 => solid(3),
            _ if disc(x - 2.8, v - 73.0, 1.4) < 0.0 => solid(1),
            _ => solid(2),
        };
    }
    if v <= 66.0 && x < half + 0.8 {
        return if x > half - 0.9 { solid(3) } else { blend(1, 2, 0.5) };
    }
    solid(0)
}

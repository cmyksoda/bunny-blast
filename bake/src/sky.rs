//! The sky over places without a ceiling: clouds that go around four times, and haze at the horizon.
//! It only turns with the view, so a tile is just a piece of the picture.

use crate::{geom::*, paint::*, vq};
use std::fmt::Write;

pub const PATTERN: u8 = 1;
/// Pixels after which the clouds repeat, a quarter turn
pub const AROUND: usize = 200;
/// Rows of the view that can show it
pub const TALL: usize = ROWS / 2;

/// First pixel of the picture in the view's first column
pub fn turned(theta: u8) -> usize {
    (theta as usize & 63) * AROUND / 64
}

/// The picture's first pixel in a tile
pub fn place(theta: u8, col: usize) -> u8 {
    ((turned(theta) + col * 8) % AROUND) as u8
}

/// Middle, size
const CLOUDS: [(f64, f64, f64); 6] = [
    (34.0, 27.0, 1.0),
    (92.0, 12.0, 0.62),
    (128.0, 43.0, 0.85),
    (178.0, 20.0, 0.8),
    (75.0, 58.0, 0.5),
    (186.0, 60.0, 0.45),
];
/// Puffs of a cloud: middle and radius
const PUFFS: [(f64, f64, f64); 5] =
    [(-15.0, 3.0, 6.0), (-6.0, -2.0, 8.5), (5.0, -5.0, 10.0), (14.0, 0.0, 7.0), (21.0, 4.0, 4.0)];

fn sample(x: f64, y: f64) -> Mix {
    for (cx, cy, size) in CLOUDS {
        let (dx, dy) = (centered(x - cx, AROUND as f64) / size, (y - cy) / size);
        // Flat at the bottom
        if dy > 6.0 {
            continue;
        }
        let deep = PUFFS.iter().map(|(px, py, r)| r - (dx - px).hypot(dy - py)).fold(-1.0, f64::max);
        if deep > 0.0 {
            // Lit from the upper left
            let lit = PUFFS.iter().map(|(px, py, r)| r - (dx - px + 2.2).hypot(dy - py + 2.6));
            let shade = if lit.fold(-1.0, f64::max) > 0.0 { 0.0 } else { 0.45 };
            return blend(1, 0, shade);
        }
    }
    let low = ((y - 30.0) / 42.0).clamp(0.0, 1.0);
    blend(2, 0, low * low * (3.0 - 2.0 * low))
}

fn tile(x: usize, row: usize) -> Tile {
    const N: usize = 4;
    std::array::from_fn(|i| {
        let (px, py) = (x + i % 8, row * 8 + i / 8);
        let mut mix = [0.0; 4];
        for n in 0..N * N {
            let at = |k: usize| (k as f64 + 0.5) / N as f64;
            let m = tone(sample(px as f64 + at(n % N), py as f64 + at(n / N)), px % AROUND, py);
            for (sum, v) in mix.iter_mut().zip(m) {
                *sum += v;
            }
        }
        pick(mix, 0.0, px % AROUND, py)
    })
}

#[derive(Default)]
pub struct Sky {
    /// Tile by [row][first pixel]
    pub tiles: Vec<u8>,
    /// Bank by [row][first pixel within a tile's width]
    pub banks: Vec<u8>,
    pub books: Vec<Vec<Tile>>,
    pub report: String,
}

impl Sky {
    /// `banks`: for the upper and the lower half of its rows
    pub fn build(banks: &[usize]) -> Sky {
        let mut out = Sky {
            tiles: vec![0; TALL * AROUND],
            banks: vec![0; TALL * 8],
            ..Sky::default()
        };
        for zone in 0..2 {
            let keys: Vec<(usize, usize)> =
                (0..TALL / 2 * 8).map(|i| (zone * TALL / 2 + i / 8, i % 8)).collect();
            let lists: Vec<Vec<Tile>> = keys
                .iter()
                .map(|(row, x)| (0..AROUND / 8).map(|n| tile(n * 8 + x, *row)).collect())
                .collect();
            let (bank, index, tiles, error) =
                vq::banks_cached(&lists, &vec![1.0; lists.len()], banks.len());
            for (((row, x), bank), index) in keys.iter().zip(bank).zip(index) {
                out.banks[row * 8 + x] = banks[bank as usize] as u8;
                for (n, tile) in index.iter().enumerate() {
                    out.tiles[row * AROUND + n * 8 + x] = *tile;
                }
            }
            out.books.push(tiles.concat());
            let _ = writeln!(out.report, "sky {zone}: error {error:.2}");
        }
        out
    }

    /// Tile number and bank
    pub fn find(&self, row: u8, x: u8) -> (u8, u8) {
        let row = row as usize;
        (self.tiles[row * AROUND + x as usize], self.banks[row * 8 + x as usize % 8])
    }
}

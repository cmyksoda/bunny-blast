//! Walls hung with satin. Folds that run from top to bottom look the same from any height, so one tile
//! fills a whole column, on steps as well as on the tallest walls.

use crate::{decor, geom::*, paint, paint::*, vq};
use std::collections::BTreeMap;
use std::fmt::Write;

/// Pattern number of such walls, after the designs of the wall tables
pub const PATTERN: u8 = decor::DESIGNS as u8;
/// Widths and amounts of haze that are told apart, and places in a pair of folds
pub const WIDTHS: usize = 64;
pub const HAZES: usize = 8;
pub const PLACES: usize = 64;
/// Height units after which the folds repeat, half a cell
const PAIR: f64 = 32.0;
/// Keeps the log of how stretched a wall is above zero
const WIDE_BIAS: f64 = 24.0;

/// Log of how much more of a wall a column shows than of one seen straight on, by angle and column
pub fn wide(angle: usize, col: usize) -> u8 {
    let k = col_dir(angle as u8, col).kx;
    let wide = ((1.0 - k * col_t(col)).powi(2) + k * k).sqrt();
    (S_OCT * wide.log2() + WIDE_BIAS).round().clamp(0.0, 255.0) as u8
}

pub fn width_class(s: u8, wide: u8) -> usize {
    (255 - s as usize + wide as usize).min(255) >> 2
}

pub fn haze_class(s: usize) -> u8 {
    (fog_at(z_of_s(s as f64)) * (HAZES - 1) as f64).round() as u8
}

/// Height units a pixel takes along the wall
fn width(class: usize) -> f64 {
    let log = class as f64 * 4.0 + 1.5 - 255.0 - WIDE_BIAS + s_of_z(1.0);
    64.0 / FX * 2f64.powf(log / S_OCT)
}

/// Satin at a place in a pair of folds: a broad one with a shine and a narrow one behind it
fn satin(u: f64, pixel: f64) -> Mix {
    let u = u.rem_euclid(PAIR);
    let crease = |at: f64, thick: f64| {
        let d = centered(u - at, PAIR).abs();
        d < (thick / 2.0).max(pixel * 0.5)
    };
    // Too far away for creases, they would come and go.
    if pixel < 2.6 && (crease(0.0, 1.5) || pixel < 1.6 && crease(20.0, 1.0)) {
        return solid(3);
    }
    let bump = |mid: f64, half: f64| (1.0 - (centered(u - mid, PAIR) / half).powi(2)).max(0.0);
    let calm = (3.4 - pixel).clamp(0.0, 1.0);
    let shine = (bump(7.5, 5.0) * 1.15 + bump(24.5, 2.6) * 0.75).min(1.0) * calm;
    let shade = (bump(17.5, 3.2) * 0.3 + bump(30.5, 2.6) * 0.34) * calm;
    if shade > 0.0 {
        blend(2, 3, shade)
    } else {
        blend(2, 1, shine)
    }
}

fn tile(class: usize, haze: usize, place: usize) -> Tile {
    let wide = width(class);
    let mid = (place as f64 + 0.5) * PAIR / PLACES as f64;
    let fog = haze as f64 / (HAZES - 1) as f64;
    paint::paint(|_, _| fog, |x, _| satin(mid + x * wide, wide))
}

#[derive(Default)]
pub struct Folds {
    /// By haze and width
    pub group: Vec<u8>,
    /// By group: its bank, and its tiles by place
    pub bank: Vec<u8>,
    pub places: Vec<u8>,
    pub tiles: Vec<Vec<Tile>>,
    pub report: String,
}

impl Folds {
    pub fn build(uses: &BTreeMap<(usize, usize), Vec<f32>>, banks: &[usize]) -> Folds {
        let mut out = Folds { group: vec![0; HAZES * WIDTHS], ..Folds::default() };
        if uses.is_empty() {
            return out;
        }
        let keys: Vec<(usize, usize)> = uses.keys().copied().collect();
        assert!(keys.len() <= 128, "{} kinds of folds don't fit a bank", keys.len());
        for (i, group) in out.group.iter_mut().enumerate() {
            let (haze, class) = (i / WIDTHS, i % WIDTHS);
            let far = |k: &(usize, usize)| k.0.abs_diff(class) + 6 * k.1.abs_diff(haze);
            *group = (0..keys.len()).min_by_key(|n| far(&keys[*n])).unwrap() as u8;
        }
        let lists: Vec<Vec<Tile>> =
            keys.iter().map(|k| (0..PLACES).map(|p| tile(k.0, k.1, p)).collect()).collect();
        let weight: Vec<f32> =
            keys.iter().map(|k| uses[k].iter().sum::<f32>().max(0.01) / PLACES as f32).collect();
        let (bank, index, tiles, error) = vq::banks_cached(&lists, &weight, banks.len());
        out.bank = bank.iter().map(|b| banks[*b as usize] as u8).collect();
        out.places = index.concat();
        out.tiles = tiles;
        let _ = writeln!(out.report, "folds: {} kinds, error {error:.2}", keys.len());
        out
    }

    /// Tile number and bank
    pub fn find(&self, class: u8, haze: u8, place: u8) -> (u8, u8) {
        let group = self.group[haze as usize * WIDTHS + class as usize] as usize;
        (self.places[group * PLACES + place as usize], self.bank[group])
    }
}

//! Paints ideal 8x8 tiles in the four color roles: 0 haze, 1 white, 2 mid, 3 dark.
//! Everything is made of straight lines and flat areas, so a few numbers describe a tile exactly.

use crate::geom::*;

pub type Tile = [u8; 64];
pub type Mix = [f64; 4];

/// Rise of an edge across one tile, in pixels. Edges come as 0..=34: falling, level (17), rising.
pub const RISES: [f64; 18] = [
    0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.5, 11.0, 13.0, 15.0, 17.5, 20.5, 24.0, 28.0, 34.0,
];
pub const LEVEL: usize = 17;

/// Cells away where the haze begins, and where nothing else is left
pub const HAZE: (f64, f64) = (3.5, 11.0);

/// Distance classes of edges, by their middle and by where the next one begins, in cells: they set the
/// haze and how thick lines are.
pub const EDGE_Z: [f64; 7] = [0.8, 1.45, 2.4, 3.8, 5.6, 7.4, 9.5];
pub const EDGE_BEGINS: [f64; 6] = [1.0, 1.9, 3.0, 4.7, 6.5, 8.4];

const BAYER: [[u8; 8]; 8] = [
    [0, 32, 8, 40, 2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44, 4, 36, 14, 46, 6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [3, 35, 11, 43, 1, 33, 9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47, 7, 39, 13, 45, 5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];

/// How much haze covers something `z` cells away.
pub fn fog_at(z: f64) -> f64 {
    ((z - HAZE.0) / (HAZE.1 - HAZE.0)).clamp(0.0, 1.0)
}

pub fn solid(i: usize) -> Mix {
    let mut m = [0.0; 4];
    m[i] = 1.0;
    m
}

/// `part` of b, the rest a
pub fn blend(a: usize, b: usize, part: f64) -> Mix {
    let mut m = [0.0; 4];
    m[a] += 1.0 - part;
    m[b] += part;
    m
}

pub fn centered(v: f64, p: f64) -> f64 {
    (v + p / 2.0).rem_euclid(p) - p / 2.0
}

fn bayer(x: usize, y: usize) -> f64 {
    (BAYER[y & 7][x & 7] as f64 + 0.5) / 64.0
}

/// The one role a sample has: halftones are settled by the pixel it is in.
pub fn tone(mix: Mix, x: usize, y: usize) -> Mix {
    let th = bayer(x + 2, y + 1);
    let mut acc = 0.0;
    for i in [3, 2, 0] {
        acc += mix[i];
        if th < acc {
            return solid(i);
        }
    }
    solid(1)
}

/// Resolves a pixel's roles, by how much of it has which one, plus haze. Lines stay nearly solid: only where
/// one lies right between two pixels, both take turns.
pub fn pick(mix: Mix, fog: f64, x: usize, y: usize) -> u8 {
    if bayer(x, y) < fog {
        return 0;
    }
    let all: f64 = mix.iter().sum();
    let w = mix.map(|m| (m / all).powi(7));
    let th = bayer(x + 2, y + 1) * w.iter().sum::<f64>();
    let mut acc = 0.0;
    for i in [3, 2, 0, 1] {
        acc += w[i];
        if th < acc {
            return i as u8;
        }
    }
    1
}

/// Samples are taken with 0, 0 in the tile's middle; `fog` gets pixel centers.
fn paint(fog: impl Fn(f64, f64) -> f64, sample: impl Fn(f64, f64) -> Mix) -> Tile {
    const N: usize = 4;
    let mut out = [0u8; 64];
    for y in 0..8 {
        for x in 0..8 {
            let mut mix = [0.0; 4];
            for j in 0..N {
                for i in 0..N {
                    let sx = x as f64 + (i as f64 + 0.5) / N as f64 - 4.0;
                    let sy = y as f64 + (j as f64 + 0.5) / N as f64 - 4.0;
                    let m = tone(sample(sx, sy), x, y);
                    for k in 0..4 {
                        mix[k] += m[k];
                    }
                }
            }
            out[y * 8 + x] = pick(mix, fog(x as f64 - 3.5, y as f64 - 3.5), x, y);
        }
    }
    out
}

// ---------------------------------------------------------------- walls

/// Haze levels of wall tiles: 0 is close enough for thick lines, 1 clear, then ever hazier.
pub const LEVELS: usize = 16;
/// Change of the haze across a tile
pub const GRADES: [f64; 5] = [-0.16, -0.06, 0.0, 0.06, 0.16];

pub fn level_fog(level: usize) -> f64 {
    (level.max(1) - 1) as f64 / 15.0
}

/// The plain face of steps, and of walls seen from an unusual height
pub fn wall(level: usize, grade: usize) -> Tile {
    let fog = level_fog(level);
    // Clear walls stay clear: no specks where the haze only just begins.
    let grade = if level < 2 { 0.0 } else { GRADES[grade] };
    paint(|x, _| (fog + grade * x / 8.0).min(1.0), |_, _| solid(2))
}

// ---------------------------------------------------------------- edges

/// What an edge separates and the trim along it
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trim {
    /// A floor's far end: dark line on whatever is behind it
    Floor,
    /// The top of a step: white nosing with a dark line under it
    Nosing,
    /// The bottom of a lintel or a door
    Lintel,
    Ceiling,
    /// A wall's baseboard and molding
    Base,
    Molding,
}

pub const TRIMS: [Trim; 6] =
    [Trim::Floor, Trim::Nosing, Trim::Lintel, Trim::Ceiling, Trim::Base, Trim::Molding];

/// Dark and white pixels of a trim
fn thickness(trim: Trim, dist: usize) -> (f64, f64) {
    let dark = if dist == 0 { 2.0 } else { 1.0 };
    let white = match trim {
        Trim::Floor | Trim::Ceiling => 0.0,
        _ => [4.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0][dist],
    };
    (dark, white)
}

/// Pixels a trim takes above and below its line
pub fn reach(kind: usize, dist: usize) -> (i32, i32) {
    let trim = TRIMS[kind];
    let (dark, white) = thickness(trim, dist);
    let both = (dark + white) as i32;
    match trim {
        Trim::Floor | Trim::Lintel | Trim::Base => (both, 0),
        Trim::Nosing | Trim::Ceiling | Trim::Molding => (0, both),
    }
}

/// `rise`: 0..=34. `y`: the line's height at the tile's middle, in pixels from the tile's top.
/// The palette is the upper surface's when y >= 4.
pub fn edge(kind: usize, dist: usize, rise: usize, y: i32) -> Tile {
    let trim = TRIMS[kind];
    let (dark, white) = thickness(trim, dist);
    let fog = fog_at(EDGE_Z[dist]);
    let lean = RISES[rise.abs_diff(LEVEL)] * (rise as f64 - LEVEL as f64).signum() / 8.0;
    // Steep lines keep their thickness across, but not more than twice as tall.
    let run = (1.0 + lean * lean).sqrt().min(2.0);
    // Mid belongs to a palette; the side drawn in the other one's has to do without.
    let (own, foreign) = (solid(2), blend(0, 1, 0.5));
    let own_above = y >= 4;
    paint(
        |_, _| fog,
        |x, sy| {
            let d = (sy - (y as f64 - 4.0) - lean * x) / run;
            let above = if own_above { own } else { foreign };
            let below = if !own_above { own } else { foreign };
            let (dark_at, white_at) = match trim {
                Trim::Floor => (-dark..0.0, 0.0..0.0),
                Trim::Ceiling => (0.0..dark, 0.0..0.0),
                Trim::Nosing => (white..white + dark, 0.0..white),
                Trim::Molding => (0.0..dark, dark..dark + white),
                Trim::Lintel | Trim::Base => (-dark..0.0, -dark - white..-dark),
            };
            if dark_at.contains(&d) {
                solid(3)
            } else if white_at.contains(&d) {
                solid(1)
            } else if d < 0.0 {
                above
            } else {
                below
            }
        },
    )
}

// ---------------------------------------------------------------- floors and ceilings

/// View angle classes in a quarter turn
pub const ANGLES: usize = 8;
/// Rows closer to the horizon are too far away for a pattern.
pub const PLAIN_ROWS: usize = 3;
/// Places in the pattern that are told apart along each of its axes
const STATES: usize = 16;
/// What repeats, in height units: a cell
const PERIOD: f64 = 64.0;

/// Everything that decides how a floor or ceiling pattern lies in a tile
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub ceil: bool,
    pub water: bool,
    /// Tiles from the horizon
    pub row: usize,
    pub height: f64,
    pub angle: usize,
    pub col: usize,
}

/// How a tile's pixels map to the pattern: units per pixel right and down, for both line families
pub struct Lay {
    n: [(f64, f64); 2],
    pub len: [f64; 2],
    yc: f64,
}

/// Checkered floors: squares half a cell wide, with a dark dot where four of them meet
fn floor_at(u: f64, v: f64) -> Mix {
    let edge = |p: f64| 16.0 - centered(p, 32.0).abs();
    let odd = |p: f64| centered(p, PERIOD).abs() > 16.0;
    if edge(u).max(edge(v)) < 0.9 {
        solid(3)
    } else if odd(u) != odd(v) {
        blend(2, 1, 0.5)
    } else {
        solid(2)
    }
}

/// Water where nothing shines on it
const DEEP: Mix = [0.0, 0.0, 0.65, 0.35];

/// Deep water with a net of light on it, brightest where its threads cross. They lie on the lines the
/// states know.
fn water_at(u: f64, v: f64) -> Mix {
    let near = |p: f64| 16.0 - centered(p, 32.0).abs();
    let (a, b) = (near(u), near(v));
    let twinkle = (centered(u - 16.0, PERIOD).abs() < 16.0) == (centered(v - 16.0, PERIOD).abs() < 16.0);
    if a + b < 5.5 && twinkle || a.min(b) < 0.8 {
        solid(1)
    } else if a.min(b) < 3.0 {
        solid(2)
    } else {
        DEEP
    }
}

/// Ceilings with a big lamp over the middle of each cell. Its edges lie where a floor's squares meet, so
/// one state fits both.
fn ceiling_at(u: f64, v: f64) -> Mix {
    let out = centered(u - 32.0, PERIOD).abs().max(centered(v - 32.0, PERIOD).abs());
    match out {
        d if d < 15.2 => solid(1),
        d if d < 16.8 => solid(3),
        _ => solid(2),
    }
}

/// Where along an axis the lines that cross it are
const LINES: [f64; 2] = [16.0, 48.0];

/// The place each state stands for: between lines, and at some distances from each of them. Far away,
/// where several lines share a tile, just even steps.
fn places(len: f64) -> Vec<(f64, bool)> {
    let reach = 5.0 * len;
    if len > 2.3 {
        return (0..STATES).map(|i| (i as f64 * PERIOD / STATES as f64, true)).collect();
    }
    let around = |at: f64| (0..7).map(move |i| (at + reach * (i as f64 / 3.0 - 1.0), true));
    let mut list: Vec<(f64, bool)> = LINES.iter().flat_map(|at| around(*at)).collect();
    list.extend([(0.0, false), (32.0, false)]);
    list
}

/// Units per pixel along a line's normal come in classes, so tables can be shared.
pub const SPREADS: usize = 16;
pub fn spread(class: usize) -> f64 {
    0.36 * 1.19f64.powi(class as i32)
}
pub fn spread_class(len: f64) -> usize {
    (0..SPREADS).min_by(|&a, &b| (spread(a) / len).ln().abs().total_cmp(&(spread(b) / len).ln().abs())).unwrap()
}

/// State of a line family for a place in the pattern
pub fn state(class: usize, units: f64) -> usize {
    let len = spread(class);
    let away = LINES.iter().map(|at| centered(units - at, PERIOD).abs()).fold(PERIOD, f64::min);
    // Out of reach of all lines, only what is between them matters.
    let close = len > 2.3 || away < 5.6 * len;
    let list = places(len);
    let far = |i: usize| centered(units - list[i].0, PERIOD).abs();
    (0..STATES).filter(|i| list[*i].1 == close).min_by(|&a, &b| far(a).total_cmp(&far(b))).unwrap()
}

impl Spot {
    pub fn lay(&self) -> Lay {
        let phi = ((self.angle as f64 + 0.5) * 90.0 / ANGLES as f64 - 45.0).to_radians();
        let (s, c) = phi.sin_cos();
        let t = col_t(self.col);
        let yc = self.row as f64 * 8.0 + 4.0;
        let z = self.height * FY / 64.0 / yc;
        let down = if self.ceil { 1.0 } else { -1.0 } * z * 64.0 / yc;
        let n = [(-s * z * 0.5, (c - t * s) * down), (c * z * 0.5, (s + t * c) * down)];
        Lay { n, len: n.map(|n| n.0.hypot(n.1)), yc }
    }

    pub fn tile(&self, lay: &Lay, a: usize, b: usize) -> Tile {
        // A state means a place in pixels, so it moves with this spot's own spread.
        let at = |state: usize, axis: usize| {
            places(spread(spread_class(lay.len[axis])))[state].0
        };
        let (u0, v0) = (at(a, 0), at(b, 1));
        let z = |y: f64| {
            self.height * FY / 64.0 / (lay.yc + if self.ceil { -y } else { y }).max(0.5)
        };
        paint(
            |_, y| fog_at(z(y)),
            |x, y| {
                let u = u0 + lay.n[0].0 * x + lay.n[0].1 * y;
                let v = v0 + lay.n[1].0 * x + lay.n[1].1 * y;
                if self.ceil {
                    ceiling_at(u, v)
                } else if self.water {
                    water_at(u, v)
                } else {
                    floor_at(u, v)
                }
            },
        )
    }
}

/// A floor or ceiling by the horizon, too far away for its pattern
pub fn plain(ceil: bool, water: bool, row: usize, height: f64) -> Tile {
    let z = |y: f64| {
        height * FY / 64.0 / (row as f64 * 8.0 + 4.0 + if ceil { -y } else { y }).max(0.5)
    };
    let mix = match (ceil, water) {
        (true, _) => solid(2),
        (_, true) => DEEP,
        // half of a floor's squares are half white
        _ => blend(2, 1, 0.25),
    };
    paint(|_, y| fog_at(z(y)), |_, _| mix)
}
